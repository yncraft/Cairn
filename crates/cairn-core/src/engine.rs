// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Fast SIMD query execution engine with Rayon parallel scanning and cooperative cancellation.

use crate::model::FileRecord;
use crate::pinyin::pinyin_matches_anchored;
use crate::syntax::{QueryExpr, SearchTerm};
use crate::text_match::normalize_for_match;
use memchr::memmem::Finder;
use rayon::prelude::*;
use regex::Regex;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

mod compiled;
mod context;
mod path_match;
use compiled::{CompiledExpr, CompiledTermPlan};
pub use context::ContentHitResolver;
pub(crate) use context::EvalContext;
use path_match::{PathMatchCache, PathPrecomputation, match_path};

/// Cooperative cancellation token checked during long scans and sorts.
#[derive(Clone, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    #[inline(always)]
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    #[inline(always)]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

pub(crate) fn execute_query_with_context(
    ctx: &EvalContext<'_>,
    query: &QueryExpr,
    cancel: &CancellationToken,
) -> Vec<u32> {
    if query.is_empty() {
        if cancel.is_cancelled() {
            return Vec::new();
        }
        let mut matched = Vec::with_capacity(ctx.records.len());
        for (idx, rec) in ctx.records.iter().enumerate() {
            if (idx & 0x3FFF) == 0 && cancel.is_cancelled() {
                return Vec::new();
            }
            if !rec.is_tombstone() {
                matched.push(idx as u32);
            }
        }
        return matched;
    }

    let compiled = CompiledExpr::compile(query);
    let path_matches = PathPrecomputation::prepare(&compiled.path_terms, ctx, cancel);
    let chunk_size = 16384;

    let scan_range = |range: Range<u32>| -> Vec<u32> {
        if cancel.is_cancelled() {
            return Vec::new();
        }

        let mut matched = Vec::new();
        let mut path_cache = PathMatchCache::default();
        for idx in range {
            let rec = &ctx.records[idx as usize];
            if rec.is_tombstone() {
                continue;
            }
            if evaluate_compiled_expr(
                rec,
                idx,
                ctx,
                &compiled.expr,
                &path_matches,
                &mut path_cache,
            ) {
                if matched.is_empty() {
                    matched.reserve(64);
                }
                matched.push(idx);
            }
        }
        matched
    };

    let total = ctx.records.len() as u32;
    let num_chunks = total.div_ceil(chunk_size as u32);
    (0..num_chunks)
        .into_par_iter()
        .flat_map(|c| {
            let start = c * chunk_size as u32;
            let end = (start + chunk_size as u32).min(total);
            scan_range(start..end)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GlobToken {
    Star,
    DoubleStar,
    Question,
    Char(char),
}

#[derive(Clone, Debug)]
enum AsciiGlobFast {
    Suffix {
        bytes: Vec<u8>,
        forbid_sep: bool,
    },
    Prefix {
        bytes: Vec<u8>,
        forbid_sep: bool,
    },
    Affix {
        prefix: Vec<u8>,
        suffix: Vec<u8>,
    },
    Contains {
        finder: Box<Finder<'static>>,
        forbid_sep: bool,
    },
    Exact {
        bytes: Vec<u8>,
    },
}

#[derive(Clone, Debug)]
struct CompiledGlob {
    tokens: Vec<GlobToken>,
    fast: Option<AsciiGlobFast>,
}

impl CompiledGlob {
    fn compile(pattern: &str, case_sensitive: bool) -> Self {
        let tokens = parse_glob_tokens(pattern, case_sensitive);
        let fast = if pattern.is_ascii() {
            Self::build_fast_kind(&tokens, case_sensitive)
        } else {
            None
        };
        Self { tokens, fast }
    }

    fn tokens_to_ascii_bytes(tokens: &[GlobToken], case_sensitive: bool) -> Option<Vec<u8>> {
        if case_sensitive {
            let mut out = Vec::with_capacity(tokens.len());
            for tok in tokens {
                match *tok {
                    GlobToken::Char(c) if c.is_ascii() => out.push(c as u8),
                    _ => return None,
                }
            }
            Some(out)
        } else {
            let mut out = Vec::with_capacity(tokens.len());
            for tok in tokens {
                match *tok {
                    GlobToken::Char(c) if c.is_ascii() => out.push((c as u8).to_ascii_lowercase()),
                    _ => return None,
                }
            }
            Some(out)
        }
    }

    fn build_fast_kind(tokens: &[GlobToken], case_sensitive: bool) -> Option<AsciiGlobFast> {
        if tokens.iter().any(|t| matches!(t, GlobToken::Question)) {
            return None;
        }
        if tokens.iter().all(|t| matches!(t, GlobToken::Char(_))) {
            let bytes = Self::tokens_to_ascii_bytes(tokens, case_sensitive)?;
            return Some(AsciiGlobFast::Exact { bytes });
        }
        if tokens.len() >= 2 && matches!(tokens[0], GlobToken::Star | GlobToken::DoubleStar) {
            let rest = &tokens[1..];
            if rest.iter().all(|t| matches!(t, GlobToken::Char(_))) {
                let bytes = Self::tokens_to_ascii_bytes(rest, case_sensitive)?;
                return Some(AsciiGlobFast::Suffix {
                    bytes,
                    forbid_sep: tokens[0] == GlobToken::Star,
                });
            }
        }
        if tokens.len() >= 2
            && matches!(
                tokens[tokens.len() - 1],
                GlobToken::Star | GlobToken::DoubleStar
            )
        {
            let head = &tokens[..tokens.len() - 1];
            if head.iter().all(|t| matches!(t, GlobToken::Char(_))) {
                let bytes = Self::tokens_to_ascii_bytes(head, case_sensitive)?;
                return Some(AsciiGlobFast::Prefix {
                    bytes,
                    forbid_sep: tokens[tokens.len() - 1] == GlobToken::Star,
                });
            }
        }
        if tokens.len() >= 3 {
            let first = tokens[0];
            let last = tokens[tokens.len() - 1];
            if (first == GlobToken::Star && last == GlobToken::Star)
                || (first == GlobToken::DoubleStar && last == GlobToken::DoubleStar)
            {
                let mid = &tokens[1..tokens.len() - 1];
                if mid.iter().all(|t| matches!(t, GlobToken::Char(_))) {
                    let bytes = Self::tokens_to_ascii_bytes(mid, case_sensitive)?;
                    if memchr::memchr2(b'\\', b'/', &bytes).is_none() {
                        return Some(AsciiGlobFast::Contains {
                            finder: Box::new(Finder::new(&bytes).into_owned()),
                            forbid_sep: first == GlobToken::Star,
                        });
                    }
                }
            }
            if let Some(star_pos) = tokens.iter().position(|&t| t == GlobToken::Star)
                && star_pos > 0
                && star_pos + 1 < tokens.len()
                && tokens[..star_pos]
                    .iter()
                    .all(|t| matches!(t, GlobToken::Char(_)))
                && tokens[star_pos + 1..]
                    .iter()
                    .all(|t| matches!(t, GlobToken::Char(_)))
            {
                let prefix = Self::tokens_to_ascii_bytes(&tokens[..star_pos], case_sensitive)?;
                let suffix = Self::tokens_to_ascii_bytes(&tokens[star_pos + 1..], case_sensitive)?;
                return Some(AsciiGlobFast::Affix { prefix, suffix });
            }
        }
        None
    }

    #[inline]
    fn matches(&self, target: &str, folded_bytes: Option<&[u8]>, case_sensitive: bool) -> bool {
        if let Some(fast) = &self.fast {
            let t_bytes = target.as_bytes();
            match fast {
                AsciiGlobFast::Exact { bytes } => {
                    if target.len() == bytes.len() && t_bytes.is_ascii() {
                        return match folded_bytes {
                            Some(folded) if !case_sensitive => folded == bytes.as_slice(),
                            _ if case_sensitive => t_bytes == bytes.as_slice(),
                            _ => t_bytes.eq_ignore_ascii_case(bytes),
                        };
                    }
                }
                AsciiGlobFast::Suffix { bytes, forbid_sep } => {
                    let lit_len = bytes.len();
                    if target.len() < lit_len {
                        return false;
                    }
                    let split = target.len() - lit_len;
                    let tail = &t_bytes[split..];
                    if tail.is_ascii() {
                        let suffix_ok = match folded_bytes {
                            Some(folded) if !case_sensitive => &folded[split..] == bytes.as_slice(),
                            _ if case_sensitive => tail == bytes.as_slice(),
                            _ => tail.eq_ignore_ascii_case(bytes),
                        };
                        if !suffix_ok {
                            return false;
                        }
                        return !*forbid_sep
                            || memchr::memchr2(b'\\', b'/', &t_bytes[..split]).is_none();
                    }
                }
                AsciiGlobFast::Prefix { bytes, forbid_sep } => {
                    let lit_len = bytes.len();
                    if target.len() < lit_len {
                        return false;
                    }
                    let head = &t_bytes[..lit_len];
                    if head.is_ascii() {
                        let prefix_ok = match folded_bytes {
                            Some(folded) if !case_sensitive => {
                                &folded[..lit_len] == bytes.as_slice()
                            }
                            _ if case_sensitive => head == bytes.as_slice(),
                            _ => head.eq_ignore_ascii_case(bytes),
                        };
                        if !prefix_ok {
                            return false;
                        }
                        return !*forbid_sep
                            || memchr::memchr2(b'\\', b'/', &t_bytes[lit_len..]).is_none();
                    }
                }
                AsciiGlobFast::Affix { prefix, suffix } => {
                    let p_len = prefix.len();
                    let s_len = suffix.len();
                    if target.len() < p_len + s_len {
                        return false;
                    }
                    let head = &t_bytes[..p_len];
                    let split = target.len() - s_len;
                    let tail = &t_bytes[split..];
                    if head.is_ascii() && tail.is_ascii() {
                        let ends_ok = match folded_bytes {
                            Some(folded) if !case_sensitive => {
                                &folded[..p_len] == prefix.as_slice()
                                    && &folded[split..] == suffix.as_slice()
                            }
                            _ if case_sensitive => {
                                head == prefix.as_slice() && tail == suffix.as_slice()
                            }
                            _ => {
                                head.eq_ignore_ascii_case(prefix)
                                    && tail.eq_ignore_ascii_case(suffix)
                            }
                        };
                        if !ends_ok {
                            return false;
                        }
                        return memchr::memchr2(b'\\', b'/', &t_bytes[p_len..split]).is_none();
                    }
                }
                AsciiGlobFast::Contains { finder, forbid_sep } => {
                    if *forbid_sep && memchr::memchr2(b'\\', b'/', t_bytes).is_some() {
                        return false;
                    }
                    if t_bytes.is_ascii() {
                        return find_ascii_folded(finder, t_bytes, case_sensitive, folded_bytes);
                    }
                }
            }
        }
        match_glob_tokens_nfa(&self.tokens, target, case_sensitive)
    }
}

fn evaluate_compiled_expr(
    rec: &FileRecord,
    idx: u32,
    ctx: &EvalContext<'_>,
    expr: &CompiledExpr,
    path_matches: &PathPrecomputation,
    path_cache: &mut PathMatchCache,
) -> bool {
    match expr {
        CompiledExpr::Term(plan) => {
            evaluate_compiled_term(rec, idx, ctx, plan, path_matches, path_cache)
        }
        CompiledExpr::And(terms) => terms
            .iter()
            .all(|sub| evaluate_compiled_expr(rec, idx, ctx, sub, path_matches, path_cache)),
        CompiledExpr::Or(terms) => terms
            .iter()
            .any(|sub| evaluate_compiled_expr(rec, idx, ctx, sub, path_matches, path_cache)),
        CompiledExpr::Not(inner) => {
            !evaluate_compiled_expr(rec, idx, ctx, inner, path_matches, path_cache)
        }
    }
}

fn evaluate_compiled_term(
    rec: &FileRecord,
    idx: u32,
    ctx: &EvalContext<'_>,
    plan: &CompiledTermPlan,
    path_matches: &PathPrecomputation,
    path_cache: &mut PathMatchCache,
) -> bool {
    let term = &plan.term;

    if term.match_nothing {
        return false;
    }

    if term.exclude_hidden && rec.is_hidden() {
        return false;
    }
    if term.exclude_system && rec.is_system() {
        return false;
    }
    if term.file_only && rec.is_dir() {
        return false;
    }
    if (term.folder_only || term.hierarchy.empty_folder_only) && !rec.is_dir() {
        return false;
    }
    if let Some(af) = term.attrib_filter
        && !af.matches(rec.flags)
    {
        return false;
    }

    if let Some(req_drive) = term.drive
        && ctx
            .drive_letter
            .is_none_or(|d| !d.eq_ignore_ascii_case(&req_drive))
    {
        return false;
    }

    if !term.ext_filter.is_empty() {
        if !rec.has_ext() {
            return false;
        }
        let ext = ctx
            .arena
            .get_ext(rec.name_offset, rec.name_len, rec.ext_offset);
        let matched = if !plan.ext_has_glob {
            term.ext_filter
                .iter()
                .any(|pattern| ext.eq_ignore_ascii_case(pattern))
        } else {
            term.ext_filter.iter().any(|pattern| {
                if pattern.contains('*') || pattern.contains('?') {
                    glob_match(pattern, ext, false)
                } else {
                    ext.eq_ignore_ascii_case(pattern)
                }
            })
        };
        if !matched {
            return false;
        }
    }

    if let Some(size_filter) = &term.size_filter
        && !size_filter.matches(rec.size)
    {
        return false;
    }
    if let Some(len_filter) = &term.len_filter {
        let name = ctx.arena.get_name(rec.name_offset, rec.name_len);
        if !len_filter.matches(name.chars().count() as u64) {
            return false;
        }
    }
    if let Some(dm_filter) = &term.dm_filter
        && !dm_filter.matches(rec.modified_ts)
    {
        return false;
    }
    if let Some(dc_filter) = &term.dc_filter
        && !dc_filter.matches(rec.created_ts)
    {
        return false;
    }

    if let Some(parent_req) = &term.hierarchy.parent_filter {
        let actual_parent =
            ctx.path_cache
                .get_parent_path_with_root(ctx.records, ctx.arena, ctx.root, idx);
        let trimmed_parent = actual_parent.trim_end_matches('\\');
        let trimmed_req = parent_req.trim_end_matches('\\');
        if !trimmed_parent.eq_ignore_ascii_case(trimmed_req) {
            return false;
        }
    }

    if term.has_extra_constraints() && !crate::query::eval_extra_term(term, rec, idx, ctx) {
        return false;
    }

    if let Some(content_query) = &term.content_query {
        return ctx.content_hit.is_some_and(|hit| hit(content_query, idx));
    }

    if term.text.is_empty() {
        return true;
    }

    if term.match_path {
        match_path(rec, idx, ctx, plan, path_matches, path_cache)
    } else {
        let name = ctx.arena.get_name(rec.name_offset, rec.name_len);
        let folded_name = ctx.arena.get_folded(rec.name_offset, rec.name_len);
        if !term.is_plain_substring() {
            match_compiled_text(name, Some(folded_name), plan)
        } else {
            plan.finder.find(folded_name).is_some()
        }
    }
}

const GREEK_CAPITAL_SIGMA: char = '\u{03A3}';

#[inline]
fn starts_with_ignore_case(target: &str, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    if target.contains(GREEK_CAPITAL_SIGMA) {
        return target.to_lowercase().starts_with(query_lower);
    }
    let mut target_chars = target.chars().flat_map(char::to_lowercase);
    for q in query_lower.chars() {
        if target_chars.next() != Some(q) {
            return false;
        }
    }
    true
}

#[inline]
fn ends_with_ignore_case(target: &str, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    if target.contains(GREEK_CAPITAL_SIGMA) {
        return target.to_lowercase().ends_with(query_lower);
    }
    let mut q_rev = query_lower.chars().rev();
    for ch in target.chars().rev() {
        let mut folded = ['\0'; 3];
        let mut len = 0usize;
        for lc in ch.to_lowercase() {
            folded[len] = lc;
            len += 1;
        }
        for i in (0..len).rev() {
            match q_rev.next() {
                Some(q) if q == folded[i] => {}
                Some(_) => return false,
                None => return true,
            }
        }
    }
    q_rev.next().is_none()
}

fn word_starts_with(word: &str, query: &str, query_lower: &str, case_sensitive: bool) -> bool {
    if query.is_empty() {
        return true;
    }
    if word.is_empty() {
        return false;
    }
    if case_sensitive {
        word.starts_with(query)
    } else if query.is_ascii()
        && word.len() >= query.len()
        && word.as_bytes()[..query.len()].is_ascii()
    {
        word.as_bytes()[..query.len()].eq_ignore_ascii_case(query.as_bytes())
    } else {
        starts_with_ignore_case(word, query_lower)
    }
}

fn word_ends_with(word: &str, query: &str, query_lower: &str, case_sensitive: bool) -> bool {
    if query.is_empty() {
        return true;
    }
    if word.is_empty() {
        return false;
    }
    if case_sensitive {
        word.ends_with(query)
    } else if query.is_ascii() && word.len() >= query.len() {
        let offset = word.len() - query.len();
        if word.as_bytes()[offset..].is_ascii() {
            word.as_bytes()[offset..].eq_ignore_ascii_case(query.as_bytes())
        } else {
            ends_with_ignore_case(word, query_lower)
        }
    } else {
        ends_with_ignore_case(word, query_lower)
    }
}

fn match_normalized_text(
    norm_target: &str,
    norm_query: &str,
    term: &SearchTerm,
    regex: Option<&Regex>,
    norm_glob: Option<&CompiledGlob>,
) -> bool {
    if term.is_regex {
        return regex.is_some_and(|re| re.is_match(norm_target));
    }
    if let Some(glob) = norm_glob {
        return glob.matches(norm_target, None, true);
    }
    if term.start_with {
        return norm_target.starts_with(norm_query);
    }
    if term.end_with {
        return norm_target.ends_with(norm_query);
    }
    if term.whole_words {
        return norm_target
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == norm_query);
    }
    if term.prefix && term.suffix {
        return norm_target
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.starts_with(norm_query) && w.ends_with(norm_query));
    }
    if term.prefix {
        return norm_target
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.starts_with(norm_query));
    }
    if term.suffix {
        return norm_target
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.ends_with(norm_query));
    }
    norm_target.contains(norm_query)
}

#[inline]
fn find_ascii_folded(
    finder: &Finder<'static>,
    target: &[u8],
    case_sensitive: bool,
    folded: Option<&[u8]>,
) -> bool {
    match folded {
        Some(folded) if !case_sensitive => finder.find(folded).is_some(),
        _ if case_sensitive => finder.find(target).is_some(),
        _ => {
            if target.len() <= 256 {
                let mut lower_buf = [0u8; 256];
                for (dst, &src) in lower_buf.iter_mut().zip(target.iter()) {
                    *dst = src.to_ascii_lowercase();
                }
                finder.find(&lower_buf[..target.len()]).is_some()
            } else {
                let lower: Vec<u8> = target.iter().map(u8::to_ascii_lowercase).collect();
                finder.find(&lower).is_some()
            }
        }
    }
}

fn match_compiled_text(target: &str, folded_bytes: Option<&[u8]>, plan: &CompiledTermPlan) -> bool {
    let term = &plan.term;
    let query = term.text.as_str();

    if term.pinyin {
        return pinyin_matches_anchored(
            target,
            query,
            plan.text_opts,
            term.start_with,
            term.end_with,
        );
    }

    if plan.text_opts.needs_custom_normalization() {
        let norm = normalize_for_match(target, plan.text_opts);
        return match_normalized_text(
            &norm,
            &plan.normalized_query,
            term,
            plan.regex.as_ref(),
            plan.normalized_glob.as_ref(),
        );
    }

    if term.is_regex {
        return plan.regex.as_ref().is_some_and(|re| re.is_match(target));
    }

    if let Some(glob) = &plan.glob {
        return glob.matches(target, folded_bytes, term.case_sensitive);
    }

    if term.start_with {
        if term.case_sensitive {
            return target.starts_with(query);
        }
        if let Some(q_ascii) = &plan.ascii_lower_bytes {
            if target.len() < q_ascii.len() {
                return false;
            }
            let head = &target.as_bytes()[..q_ascii.len()];
            if head.is_ascii() {
                return match folded_bytes {
                    Some(folded) => &folded[..q_ascii.len()] == q_ascii.as_slice(),
                    None => head.eq_ignore_ascii_case(q_ascii),
                };
            }
        }
        return starts_with_ignore_case(target, &plan.lower);
    }

    if term.end_with {
        if term.case_sensitive {
            return target.ends_with(query);
        }
        if let Some(q_ascii) = &plan.ascii_lower_bytes {
            if target.len() < q_ascii.len() {
                return false;
            }
            let offset = target.len() - q_ascii.len();
            let tail = &target.as_bytes()[offset..];
            if tail.is_ascii() {
                return match folded_bytes {
                    Some(folded) => &folded[offset..] == q_ascii.as_slice(),
                    None => tail.eq_ignore_ascii_case(q_ascii),
                };
            }
        }
        return ends_with_ignore_case(target, &plan.lower);
    }

    if term.whole_words {
        let words = target.split(|c: char| !c.is_alphanumeric());
        if term.case_sensitive {
            return words.into_iter().any(|w| w == query);
        } else if query.is_ascii() {
            return words.into_iter().any(|w| w.eq_ignore_ascii_case(query));
        } else {
            return words.into_iter().any(|w| {
                if w.eq_ignore_ascii_case(query) {
                    true
                } else if w.is_ascii() {
                    false
                } else {
                    w.to_lowercase() == plan.lower
                }
            });
        }
    }

    if term.prefix && term.suffix {
        let words = target.split(|c: char| !c.is_alphanumeric());
        return words.into_iter().any(|w| {
            word_starts_with(w, query, &plan.lower, term.case_sensitive)
                && word_ends_with(w, query, &plan.lower, term.case_sensitive)
        });
    }

    if term.prefix {
        let words = target.split(|c: char| !c.is_alphanumeric());
        return words
            .into_iter()
            .any(|w| word_starts_with(w, query, &plan.lower, term.case_sensitive));
    }

    if term.suffix {
        let words = target.split(|c: char| !c.is_alphanumeric());
        return words
            .into_iter()
            .any(|w| word_ends_with(w, query, &plan.lower, term.case_sensitive));
    }

    if term.case_sensitive {
        target.contains(query)
    } else if plan.ascii_lower_bytes.is_some() {
        find_ascii_folded(&plan.finder, target.as_bytes(), false, None)
    } else {
        target.to_lowercase().contains(&plan.lower)
    }
}

fn parse_glob_tokens(pattern: &str, case_sensitive: bool) -> Vec<GlobToken> {
    let p_chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < p_chars.len() {
        if p_chars[i] == '*' {
            if i + 1 < p_chars.len() && p_chars[i + 1] == '*' {
                while i < p_chars.len() && p_chars[i] == '*' {
                    i += 1;
                }
                tokens.push(GlobToken::DoubleStar);
            } else {
                tokens.push(GlobToken::Star);
                i += 1;
            }
        } else if p_chars[i] == '?' {
            tokens.push(GlobToken::Question);
            i += 1;
        } else {
            let ch = if case_sensitive {
                p_chars[i]
            } else {
                p_chars[i].to_lowercase().next().unwrap_or(p_chars[i])
            };
            tokens.push(GlobToken::Char(ch));
            i += 1;
        }
    }
    tokens
}

/// Unicode-aware glob matching supporting `*` (no separator), `**` (with separators), and `?` (single char).
pub fn glob_match(pattern: &str, text: &str, case_sensitive: bool) -> bool {
    let tokens = parse_glob_tokens(pattern, case_sensitive);
    match_glob_tokens_nfa(&tokens, text, case_sensitive)
}

fn match_glob_tokens_nfa(tokens: &[GlobToken], text: &str, case_sensitive: bool) -> bool {
    let state_count = tokens.len() + 1;
    if state_count <= 65 {
        let mut curr = [false; 65];
        let mut next = [false; 65];
        run_glob_nfa(
            tokens,
            text,
            case_sensitive,
            &mut curr[..state_count],
            &mut next[..state_count],
        )
    } else {
        let mut curr = vec![false; state_count];
        let mut next = vec![false; state_count];
        run_glob_nfa(tokens, text, case_sensitive, &mut curr, &mut next)
    }
}

fn run_glob_nfa(
    tokens: &[GlobToken],
    text: &str,
    case_sensitive: bool,
    curr: &mut [bool],
    next: &mut [bool],
) -> bool {
    let end = tokens.len();
    curr[0] = true;
    for pos in 0..end {
        if curr[pos] && matches!(tokens[pos], GlobToken::Star | GlobToken::DoubleStar) {
            curr[pos + 1] = true;
        }
    }

    for ch in text.chars() {
        let is_sep = ch == '\\' || ch == '/';
        let norm = if case_sensitive {
            ch
        } else {
            ch.to_lowercase().next().unwrap_or(ch)
        };
        let mut any_active = false;
        for pos in 0..end {
            if !curr[pos] {
                continue;
            }
            match tokens[pos] {
                GlobToken::DoubleStar => {
                    next[pos] = true;
                    any_active = true;
                }
                GlobToken::Star => {
                    if !is_sep {
                        next[pos] = true;
                        any_active = true;
                    }
                }
                GlobToken::Question => {
                    if !is_sep {
                        next[pos + 1] = true;
                        any_active = true;
                    }
                }
                GlobToken::Char(expected) => {
                    if norm == expected {
                        next[pos + 1] = true;
                        any_active = true;
                    }
                }
            }
        }
        if !any_active {
            return false;
        }
        for pos in 0..end {
            if next[pos] && matches!(tokens[pos], GlobToken::Star | GlobToken::DoubleStar) {
                next[pos + 1] = true;
            }
        }
        curr.copy_from_slice(next);
        next.fill(false);
    }

    curr[end]
}

#[cfg(test)]
#[path = "../../tests/cairn-core/engine/tests.rs"]
mod tests;
