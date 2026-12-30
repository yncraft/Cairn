// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Everything search syntax AST and recursive-descent parser.
//!
//! Enforces:
//! - Default OR (`|`) has higher precedence than AND (spaces).
//! - Explicit grouping `<...>`
//! - Quoted strings `"..."`
//! - Negation `!`
//! - Modifiers and functions

use crate::filter::{AttribFilter, DateFilter, DupeMode, SizeFilter};
use crate::property_store::PropertyKind;
use crate::sort::SortSpec;

mod constraints;
mod parser;

pub use constraints::QueryDefaults;
pub(crate) use constraints::{HierarchyConstraints, PropertyConstraints};
pub use parser::{parse_query, parse_query_with, parse_query_with_extensions};

#[cfg(test)]
use parser::parse_search_term;

const MAX_CONTENT_TERM_BYTES: usize = 4096;
/// Maximum content terms allowed per query; enforced at the request boundary.
pub const MAX_CONTENT_TERMS: usize = 16;
/// Upper bound on distinct `child:` constraints in one query.
pub const MAX_CHILD_FILTERS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub enum QueryExpr {
    Term(Box<SearchTerm>),
    And(Vec<QueryExpr>),
    Or(Vec<QueryExpr>),
    Not(Box<QueryExpr>),
}

impl QueryExpr {
    pub fn term(term: SearchTerm) -> Self {
        Self::Term(Box::new(term))
    }

    pub fn is_empty(&self) -> bool {
        match self {
            QueryExpr::Term(t) => t.is_empty(),
            QueryExpr::And(v) | QueryExpr::Or(v) => v.is_empty(),
            QueryExpr::Not(n) => n.is_empty(),
        }
    }

    /// The drive a textless query scopes to, when that is its only constraint.
    pub fn drive_scope(&self) -> Option<char> {
        match self {
            QueryExpr::Term(term) => term.drive_scope(),
            QueryExpr::And(items) if items.len() == 1 => items[0].drive_scope(),
            QueryExpr::And(_) | QueryExpr::Or(_) | QueryExpr::Not(_) => None,
        }
    }

    /// Collects search terms that should be highlighted in search results.
    pub fn collect_highlight_terms(&self) -> Vec<String> {
        let mut terms = Vec::new();
        self.collect_terms_inner(&mut terms);
        terms.sort();
        terms.dedup();
        terms
    }

    fn collect_terms_inner(&self, out: &mut Vec<String>) {
        match self {
            QueryExpr::Term(t) => {
                let clean = t.text.trim().trim_matches('*').trim_matches('?');
                if !clean.is_empty() {
                    out.push(clean.to_string());
                }
            }
            QueryExpr::And(subs) | QueryExpr::Or(subs) => {
                for s in subs {
                    s.collect_terms_inner(out);
                }
            }
            QueryExpr::Not(_) => {}
        }
    }

    /// Number of content-term occurrences in the expression. Duplicates and negated terms count
    /// like any other occurrence: every occurrence adds per-record evaluation work, so the
    /// request limit applies to this count.
    pub fn content_term_count(&self) -> usize {
        match self {
            QueryExpr::Term(t) => usize::from(t.content_query.is_some()),
            QueryExpr::And(subs) | QueryExpr::Or(subs) => {
                subs.iter().map(Self::content_term_count).sum()
            }
            QueryExpr::Not(inner) => inner.content_term_count(),
        }
    }

    /// Number of `child:` constraints. Each distinct pattern allocates a per-record match table
    /// during hierarchy evaluation, so the request boundary caps this count.
    pub fn child_filter_count(&self) -> usize {
        let mut patterns = std::collections::HashSet::new();
        self.visit_terms(&mut |term| {
            if let Some(pattern) = term.hierarchy.child_filter.as_deref() {
                patterns.insert(pattern.to_owned());
            }
        });
        patterns.len()
    }

    pub fn extract_content_queries(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.extract_content_queries_inner(&mut out);
        out.sort();
        out.dedup();
        out
    }

    fn extract_content_queries_inner(&self, out: &mut Vec<String>) {
        match self {
            QueryExpr::Term(t) => {
                if let Some(cq) = &t.content_query {
                    let trimmed = cq.trim();
                    if !trimmed.is_empty() {
                        out.push(trimmed.to_string());
                    }
                }
            }
            QueryExpr::And(subs) | QueryExpr::Or(subs) => {
                for s in subs {
                    s.extract_content_queries_inner(out);
                }
            }
            QueryExpr::Not(inner) => {
                inner.extract_content_queries_inner(out);
            }
        }
    }

    /// The content terms written under a positive polarity. A term below an odd number of Not
    /// nodes can never be the reason a row matched, so it must not contribute a snippet or a
    /// content badge either.
    pub fn extract_positive_content_queries(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_positive_content_queries(true, &mut out);
        out.sort();
        out.dedup();
        out
    }

    fn collect_positive_content_queries(&self, positive: bool, out: &mut Vec<String>) {
        match self {
            QueryExpr::Term(term) => {
                if positive && let Some(content) = &term.content_query {
                    let trimmed = content.trim();
                    if !trimmed.is_empty() {
                        out.push(trimmed.to_string());
                    }
                }
            }
            QueryExpr::And(subs) | QueryExpr::Or(subs) => {
                for sub in subs {
                    sub.collect_positive_content_queries(positive, out);
                }
            }
            QueryExpr::Not(inner) => inner.collect_positive_content_queries(!positive, out),
        }
    }

    /// The terms of a disjunction that one merged content search can answer: an `Or` of two or
    /// more terms, each carrying no constraint besides its content query. Any other shape keeps
    /// the record-by-record evaluator.
    pub fn pure_content_disjunction(&self) -> Option<Vec<String>> {
        let QueryExpr::Or(subs) = self else {
            return None;
        };
        if subs.len() < 2 {
            return None;
        }
        let mut terms = Vec::with_capacity(subs.len());
        for sub in subs {
            let QueryExpr::Term(term) = sub else {
                return None;
            };
            if sub.strip_content_queries().is_some() {
                return None;
            }
            let content = term.content_query.as_deref()?.trim();
            if content.is_empty() {
                return None;
            }
            terms.push(content.to_string());
        }
        Some(terms)
    }

    /// Strips out `content:` constraints from this expression to evaluate MFT metadata/path filters.
    /// Returns `None` if the expression only contained content search constraints.
    pub fn strip_content_queries(&self) -> Option<QueryExpr> {
        match self {
            QueryExpr::Term(t) => {
                if t.content_query.is_some() {
                    let mut stripped = t.clone();
                    stripped.content_query = None;
                    if stripped.is_empty() {
                        None
                    } else {
                        Some(QueryExpr::Term(stripped))
                    }
                } else {
                    Some(QueryExpr::Term(t.clone()))
                }
            }
            QueryExpr::And(subs) => {
                let filtered: Vec<QueryExpr> = subs
                    .iter()
                    .filter_map(QueryExpr::strip_content_queries)
                    .collect();
                if filtered.is_empty() {
                    None
                } else if filtered.len() == 1 {
                    Some(filtered.into_iter().next().unwrap())
                } else {
                    Some(QueryExpr::And(filtered))
                }
            }
            QueryExpr::Or(subs) => {
                let filtered: Vec<QueryExpr> = subs
                    .iter()
                    .filter_map(QueryExpr::strip_content_queries)
                    .collect();
                if filtered.is_empty() {
                    None
                } else if filtered.len() == 1 {
                    Some(filtered.into_iter().next().unwrap())
                } else {
                    Some(QueryExpr::Or(filtered))
                }
            }
            QueryExpr::Not(inner) => inner
                .strip_content_queries()
                .map(|stripped| QueryExpr::Not(Box::new(stripped))),
        }
    }

    /// Returns `true` when this expression carries no filtering constraint (e.g., empty or `sort:` only).
    pub fn is_unfiltered(&self) -> bool {
        match self {
            QueryExpr::Term(t) => t.is_unfiltered(),
            QueryExpr::And(v) => v.iter().all(Self::is_unfiltered),
            QueryExpr::Or(v) => !v.is_empty() && v.iter().all(Self::is_unfiltered),
            QueryExpr::Not(_) => false,
        }
    }

    /// Returns the last explicit `sort:` specification attached to the query, if any.
    pub fn extract_sort_spec(&self) -> Option<SortSpec> {
        let mut out = None;
        self.visit_terms(&mut |t| {
            if let Some(s) = &t.sort_override {
                out = Some(s.clone());
            }
        });
        out
    }

    /// Collects the distinct [`PropertyKind`] side tables required by extended attribute filters.
    pub fn required_property_kinds(&self) -> Vec<PropertyKind> {
        let mut kinds = Vec::new();
        self.visit_terms(&mut |t| {
            kinds.extend(t.required_properties());
        });
        kinds.sort();
        kinds.dedup();
        kinds
    }

    /// Returns `true` when evaluation needs directory depth or child counts (`depth:`, `child*:`, `empty:`).
    pub fn uses_hierarchy(&self) -> bool {
        let mut needed = false;
        self.visit_terms(&mut |t| {
            if t.hierarchy.needs_oracle() {
                needed = true;
            }
        });
        needed
    }

    /// Returns `true` when evaluation needs duplicate/uniqueness counting (`dupe:`, `unique:`).
    pub fn uses_dupes(&self) -> bool {
        let mut needed = false;
        self.visit_terms(&mut |t| {
            if t.dupe_mode.is_some() {
                needed = true;
            }
        });
        needed
    }

    fn visit_terms(&self, visitor: &mut impl FnMut(&SearchTerm)) {
        match self {
            QueryExpr::Term(t) => visitor(t),
            QueryExpr::And(subs) | QueryExpr::Or(subs) => {
                for s in subs {
                    s.visit_terms(visitor);
                }
            }
            QueryExpr::Not(inner) => inner.visit_terms(visitor),
        }
    }
}

/// One search item of a [`QueryExpr`]: its text plus the modifiers that apply to that text.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SearchTerm {
    pub(crate) text: String,
    pub(crate) case_sensitive: bool,
    pub(crate) whole_words: bool,
    pub(crate) whole_filename: bool,
    pub(crate) match_path: bool,
    pub(crate) is_regex: bool,
    pub(crate) file_only: bool,
    pub(crate) folder_only: bool,
    pub(crate) prefix: bool,
    pub(crate) suffix: bool,
    pub(crate) start_with: bool,
    pub(crate) end_with: bool,
    pub(crate) pinyin: bool,
    pub(crate) ignore_punctuation: bool,
    pub(crate) ignore_whitespace: bool,
    pub(crate) ignore_diacritics: bool,
    pub(crate) drive: Option<char>,
    pub(crate) ext_filter: Vec<String>,
    pub(crate) size_filter: Option<SizeFilter>,
    pub(crate) dm_filter: Option<DateFilter>,
    pub(crate) dc_filter: Option<DateFilter>,
    pub(crate) content_query: Option<String>,
    pub(crate) hierarchy: HierarchyConstraints,
    pub(crate) properties: PropertyConstraints,
    pub(crate) len_filter: Option<SizeFilter>,
    pub(crate) attrib_filter: Option<AttribFilter>,
    pub(crate) dupe_mode: Option<DupeMode>,
    pub(crate) sort_override: Option<SortSpec>,
    pub(crate) exclude_hidden: bool,
    pub(crate) exclude_system: bool,
    pub(crate) match_nothing: bool,
}

impl SearchTerm {
    /// Builds an item that matches no record.
    pub fn match_nothing() -> Self {
        Self {
            match_nothing: true,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.match_nothing && self.has_no_constraints() && self.sort_override.is_none()
    }

    fn is_unfiltered(&self) -> bool {
        !self.match_nothing && self.has_no_constraints()
    }

    fn has_no_constraints(&self) -> bool {
        self.text.is_empty() && self.drive.is_none() && self.rest_is_empty()
    }

    fn rest_is_empty(&self) -> bool {
        self.ext_filter.is_empty()
            && self.size_filter.is_none()
            && self.dm_filter.is_none()
            && self.dc_filter.is_none()
            && self.hierarchy.is_empty()
            && self.content_query.is_none()
            && self.len_filter.is_none()
            && self.attrib_filter.is_none()
            && self.dupe_mode.is_none()
            && self.properties.is_empty()
            && !self.file_only
            && !self.folder_only
            && !self.exclude_hidden
            && !self.exclude_system
    }

    pub fn has_hierarchy(&self) -> bool {
        !self.hierarchy.is_empty()
    }

    pub fn required_properties(&self) -> Vec<PropertyKind> {
        self.properties.required_properties()
    }

    pub fn has_extra_constraints(&self) -> bool {
        self.hierarchy.needs_oracle() || self.dupe_mode.is_some() || !self.properties.is_empty()
    }

    pub fn is_plain_substring(&self) -> bool {
        !self.match_nothing
            && !self.text.is_empty()
            && !self.case_sensitive
            && !self.is_regex
            && !self.whole_filename
            && !self.prefix
            && !self.suffix
            && !self.start_with
            && !self.end_with
            && !self.whole_words
            && !self.pinyin
            && !self.ignore_punctuation
            && !self.ignore_whitespace
            && !self.ignore_diacritics
    }

    /// The drive this item scopes to when the drive is its only constraint.
    pub fn drive_scope(&self) -> Option<char> {
        let drive = self.drive?;
        (!self.match_nothing
            && self.sort_override.is_none()
            && self.text.is_empty()
            && self.rest_is_empty())
        .then_some(drive)
    }
}

const MACRO_EXTENSIONS: [(&str, &str); 6] = [
    ("audio", "mp3;wav;flac;aac;ogg;wma;m4a;opus;ape"),
    (
        "doc",
        "doc;docx;xls;xlsx;ppt;pptx;pdf;txt;md;rtf;csv;odt;ods;odp",
    ),
    ("exe", "exe;bat;cmd;msi;ps1;vbs;com;scr"),
    (
        "image",
        "jpg;jpeg;png;gif;bmp;webp;svg;ico;tiff;tif;psd;raw",
    ),
    ("video", "mp4;mkv;avi;mov;wmv;flv;webm;m4v;rmvb"),
    ("zip", "zip;rar;7z;tar;gz;bz2;xz;iso;cab"),
];

/// The quick-filter macro names that accept a service-side extension override, derived
/// from the built-in lists so the two can never drift apart.
pub const QUICK_FILTER_MACRO_NAMES: [&str; MACRO_EXTENSIONS.len()] = macro_names();

const fn macro_names() -> [&'static str; MACRO_EXTENSIONS.len()] {
    let mut names = [""; MACRO_EXTENSIONS.len()];
    let mut index = 0;
    while index < MACRO_EXTENSIONS.len() {
        names[index] = MACRO_EXTENSIONS[index].0;
        index += 1;
    }
    names
}

#[cfg(test)]
#[path = "../../tests/cairn-core/syntax/tests.rs"]
mod tests;
