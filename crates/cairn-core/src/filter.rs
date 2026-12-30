// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Size and Date filter evaluation against file records.

use crate::model::{
    FLAG_ARCHIVE, FLAG_COMPRESSED, FLAG_DIRECTORY, FLAG_HIDDEN, FLAG_READONLY, FLAG_REPARSE_POINT,
    FLAG_SPARSE, FLAG_SYSTEM,
};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub enum SizeOp {
    Lt(u64),
    Lte(u64),
    Gt(u64),
    Gte(u64),
    Eq(u64),
    Neq(u64),
    Range(u64, u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SizeFilter {
    pub op: SizeOp,
}

fn split_cmp_op(s: &str) -> (&'static str, &str) {
    if let Some(rest) = s.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = s.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = s.strip_prefix("!=") {
        ("!=", rest)
    } else if let Some(rest) = s.strip_prefix("==") {
        ("==", rest)
    } else if let Some(rest) = s.strip_prefix('>') {
        (">", rest)
    } else if let Some(rest) = s.strip_prefix('<') {
        ("<", rest)
    } else if let Some(rest) = s.strip_prefix('=') {
        ("=", rest)
    } else {
        ("", s)
    }
}

impl SizeFilter {
    pub fn matches(&self, size: u64) -> bool {
        match self.op {
            SizeOp::Lt(v) => size < v,
            SizeOp::Lte(v) => size <= v,
            SizeOp::Gt(v) => size > v,
            SizeOp::Gte(v) => size >= v,
            SizeOp::Eq(v) => size == v,
            SizeOp::Neq(v) => size != v,
            SizeOp::Range(min, max) => size >= min && size <= max,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::parse_with(s, parse_size_val)
    }

    /// Parses a comparison or range expression using `parse_val` for each scalar operand.
    pub fn parse_with(s: &str, parse_val: fn(&str) -> Option<u64>) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }

        if let Some((left, right)) = trimmed.split_once("..") {
            let min = parse_val(left)?;
            let max = parse_val(right)?;
            return Some(Self {
                op: SizeOp::Range(min, max),
            });
        }
        if let Some((left, right)) = trimmed.split_once('-')
            && !left.is_empty()
            && !right.is_empty()
            && let (Some(min), Some(max)) = (parse_val(left), parse_val(right))
        {
            return Some(Self {
                op: SizeOp::Range(min, max),
            });
        }

        let (cmp_op, rest) = split_cmp_op(trimmed);
        let value = parse_val(rest)?;
        Some(Self {
            op: match cmp_op {
                ">=" => SizeOp::Gte(value),
                ">" => SizeOp::Gt(value),
                "<=" => SizeOp::Lte(value),
                "<" => SizeOp::Lt(value),
                "!=" => SizeOp::Neq(value),
                _ => SizeOp::Eq(value),
            },
        })
    }
}

pub(crate) fn parse_u64_filter(s: &str) -> Option<SizeFilter> {
    SizeFilter::parse_with(s, parse_plain_u64)
}

fn parse_plain_u64(s: &str) -> Option<u64> {
    s.trim().parse::<u64>().ok()
}

pub(crate) fn parse_duration_filter(s: &str) -> Option<SizeFilter> {
    SizeFilter::parse_with(s, parse_duration_ms)
}

fn finite_scaled_u64(val: f64, scale: f64) -> Option<u64> {
    if !val.is_finite() || val < 0.0 || !scale.is_finite() || scale < 0.0 {
        return None;
    }
    let scaled = (val * scale).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled >= u64::MAX as f64 {
        return None;
    }
    Some(scaled as u64)
}

fn parse_duration_ms(s: &str) -> Option<u64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains(':') {
        let parts: Vec<&str> = trimmed.split(':').collect();
        if !(2..=3).contains(&parts.len()) {
            return None;
        }
        let secs_f: f64 = parts.last()?.trim().parse().ok()?;
        let mut total_secs = secs_f;
        if parts.len() == 2 {
            let mins: f64 = parts[0].trim().parse().ok()?;
            if !mins.is_finite() || mins < 0.0 || !secs_f.is_finite() || secs_f < 0.0 {
                return None;
            }
            total_secs += mins * 60.0;
        } else {
            let hrs: f64 = parts[0].trim().parse().ok()?;
            let mins: f64 = parts[1].trim().parse().ok()?;
            if !hrs.is_finite()
                || hrs < 0.0
                || !mins.is_finite()
                || mins < 0.0
                || !secs_f.is_finite()
                || secs_f < 0.0
            {
                return None;
            }
            total_secs += hrs * 3600.0 + mins * 60.0;
        }
        return finite_scaled_u64(total_secs, 1000.0);
    }

    let lower = trimmed.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut total_ms = 0.0f64;
    let mut pos = 0usize;
    let mut tokens = 0usize;
    let mut prev_rank: Option<u8> = None;
    while pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let num_start = pos;
        if matches!(bytes[pos], b'+' | b'-') {
            pos += 1;
        }
        let mut seen_digit = false;
        while pos < bytes.len() && (bytes[pos].is_ascii_digit() || bytes[pos] == b'.') {
            seen_digit |= bytes[pos].is_ascii_digit();
            pos += 1;
        }
        if !seen_digit {
            return None;
        }
        if pos < bytes.len() && bytes[pos] == b'e' {
            let mut exp = pos + 1;
            if exp < bytes.len() && matches!(bytes[exp], b'+' | b'-') {
                exp += 1;
            }
            if exp < bytes.len() && bytes[exp].is_ascii_digit() {
                pos = exp;
                while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                    pos += 1;
                }
            }
        }
        let num_end = pos;
        let val: f64 = lower[num_start..num_end].parse().ok()?;
        if !val.is_finite() || val < 0.0 {
            return None;
        }
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let unit_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_alphabetic() {
            pos += 1;
        }
        if unit_start == pos {
            if tokens == 0 && lower[pos..].trim().is_empty() {
                return finite_scaled_u64(val, 1000.0);
            }
            return None;
        }
        let (unit_ms, rank) = match &lower[unit_start..pos] {
            "h" | "hr" | "hrs" | "hour" | "hours" => (3_600_000.0, 3u8),
            "m" | "min" | "mins" | "minute" | "minutes" => (60_000.0, 2u8),
            "s" | "sec" | "secs" | "second" | "seconds" => (1_000.0, 1u8),
            "ms" => (1.0, 0u8),
            _ => return None,
        };
        if rank == 0 && tokens > 0 {
            return None;
        }
        if prev_rank.is_some_and(|prev| rank >= prev) {
            return None;
        }
        prev_rank = Some(rank);
        total_ms += val * unit_ms;
        if !total_ms.is_finite() {
            return None;
        }
        tokens += 1;
    }
    if tokens == 0 {
        return None;
    }
    finite_scaled_u64(total_ms, 1.0)
}

pub(crate) fn parse_framerate_filter(s: &str) -> Option<SizeFilter> {
    SizeFilter::parse_with(s, parse_framerate_mfps)
}

fn parse_framerate_mfps(s: &str) -> Option<u64> {
    let lower = s.trim().to_ascii_lowercase();
    let num = lower.strip_suffix("fps").unwrap_or(&lower).trim();
    let fps: f64 = num.parse().ok()?;
    finite_scaled_u64(fps, 1000.0)
}

/// Bitmask attribute matcher for `attrib:` queries (`R`, `H`, `S`, `D`, `A`, `C`, `P`, `L`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttribFilter {
    pub required_mask: u16,
    pub forbidden_mask: u16,
}

impl AttribFilter {
    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        let mut required_mask = 0u16;
        let mut forbidden_mask = 0u16;
        let mut negate_next = false;

        for ch in s.chars() {
            match ch {
                '-' | '!' => negate_next = true,
                '+' => negate_next = false,
                _ => {
                    let bit = match ch.to_ascii_uppercase() {
                        'R' => FLAG_READONLY,
                        'H' => FLAG_HIDDEN,
                        'S' => FLAG_SYSTEM,
                        'D' => FLAG_DIRECTORY,
                        'A' => FLAG_ARCHIVE,
                        'C' => FLAG_COMPRESSED,
                        'P' => FLAG_SPARSE,
                        'L' => FLAG_REPARSE_POINT,
                        _ => return None,
                    };
                    if negate_next {
                        forbidden_mask |= bit;
                    } else {
                        required_mask |= bit;
                    }
                }
            }
        }

        if required_mask == 0 && forbidden_mask == 0 {
            return None;
        }
        Some(Self {
            required_mask,
            forbidden_mask,
        })
    }

    #[inline]
    pub const fn matches(self, flags: u16) -> bool {
        (flags & self.required_mask) == self.required_mask && (flags & self.forbidden_mask) == 0
    }
}

/// Resolution filter for `dimensions:`, `width:`, and `height:`.
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionsFilter {
    pub width: Option<SizeFilter>,
    pub height: Option<SizeFilter>,
}

impl DimensionsFilter {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        match trimmed.to_ascii_lowercase().as_str() {
            "4k" | "uhd" => {
                return Some(Self {
                    width: Some(SizeFilter {
                        op: SizeOp::Gte(3840),
                    }),
                    height: Some(SizeFilter {
                        op: SizeOp::Gte(2160),
                    }),
                });
            }
            "1080p" | "fhd" => {
                return Some(Self {
                    width: Some(SizeFilter {
                        op: SizeOp::Eq(1920),
                    }),
                    height: Some(SizeFilter {
                        op: SizeOp::Eq(1080),
                    }),
                });
            }
            "720p" | "hd" => {
                return Some(Self {
                    width: Some(SizeFilter {
                        op: SizeOp::Eq(1280),
                    }),
                    height: Some(SizeFilter {
                        op: SizeOp::Eq(720),
                    }),
                });
            }
            _ => {}
        }

        let (op_prefix, body) = split_cmp_op(trimmed);

        let sep = ['x', 'X', '*', '×'];
        let (w_raw, h_raw) = body.split_once(sep)?;
        let w_trim = w_raw.trim();
        let h_trim = h_raw.trim();

        let width = if w_trim == "*" || w_trim.is_empty() {
            None
        } else {
            Some(parse_u64_filter(&format!("{op_prefix}{w_trim}"))?)
        };
        let height = if h_trim == "*" || h_trim.is_empty() {
            None
        } else {
            Some(parse_u64_filter(&format!("{op_prefix}{h_trim}"))?)
        };
        if width.is_none() && height.is_none() {
            return None;
        }
        Some(Self { width, height })
    }

    #[inline]
    pub fn matches(&self, w: u32, h: u32) -> bool {
        let w_ok = self.width.as_ref().is_none_or(|f| f.matches(w as u64));
        let h_ok = self.height.as_ref().is_none_or(|f| f.matches(h as u64));
        w_ok && h_ok
    }
}

/// Duplicate / uniqueness mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DupeMode {
    Name,
    Size,
    NamePart,
    NameAndSize,
    UniqueName,
}

fn parse_size_val(s: &str) -> Option<u64> {
    let s = s.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }

    let (num_part, multiplier) = if s.ends_with("tb") {
        (&s[..s.len() - 2], 1024u64 * 1024 * 1024 * 1024)
    } else if s.ends_with("gb") {
        (&s[..s.len() - 2], 1024u64 * 1024 * 1024)
    } else if s.ends_with("mb") {
        (&s[..s.len() - 2], 1024u64 * 1024)
    } else if s.ends_with("kb") {
        (&s[..s.len() - 2], 1024u64)
    } else if s.ends_with('t') {
        (&s[..s.len() - 1], 1024u64 * 1024 * 1024 * 1024)
    } else if s.ends_with('g') {
        (&s[..s.len() - 1], 1024u64 * 1024 * 1024)
    } else if s.ends_with('m') {
        (&s[..s.len() - 1], 1024u64 * 1024)
    } else if s.ends_with('k') {
        (&s[..s.len() - 1], 1024u64)
    } else if s.ends_with('b') {
        (&s[..s.len() - 1], 1u64)
    } else {
        (s.as_str(), 1u64)
    };

    let num_part = num_part.trim();
    if let Ok(exact) = num_part.parse::<u64>() {
        return exact.checked_mul(multiplier);
    }
    let num: f64 = num_part.parse().ok()?;
    finite_scaled_u64(num, multiplier as f64)
}

#[derive(Clone, Debug, PartialEq)]
pub enum DateOp {
    /// Matches `ts < v`. The parser puts `v` at the span start for `<` and at the span end for
    /// `<=`, so the operator decides which edge of the written date is compared.
    Lt(i64),
    /// Matches `ts >= v`. The parser puts `v` at the span start for `>=` and at the span end for
    /// `>`, mirroring [`DateOp::Lt`].
    Gt(i64),
    /// Matches the half-open span `min <= ts < max` of an equality date.
    Range(i64, i64),
    /// Matches outside the half-open span.
    Neq(i64, i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DateFilter {
    pub op: DateOp,
}

impl DateFilter {
    pub fn matches(&self, ts: i64) -> bool {
        let ts = crate::time::timestamp_to_unix_seconds(ts);
        match self.op {
            DateOp::Lt(v) => ts < v,
            DateOp::Gt(v) => ts >= v,
            DateOp::Range(min, max) => ts >= min && ts < max,
            DateOp::Neq(min, max) => ts < min || ts >= max,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }

        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;

        if let Some((left, right)) = trimmed.split_once("..") {
            let (min, _) = parse_date_span(left, now_sec)?;
            let (_, max) = parse_date_span(right, now_sec)?;
            return Some(Self {
                op: DateOp::Range(min, max),
            });
        }

        let (cmp_op, rest) = split_cmp_op(trimmed);
        if let Some((start, end)) = parse_date_span(rest, now_sec) {
            return Some(Self {
                op: match cmp_op {
                    "!=" => DateOp::Neq(start, end),
                    ">=" => DateOp::Gt(start),
                    ">" => DateOp::Gt(end),
                    "<=" => DateOp::Lt(end),
                    "<" => DateOp::Lt(start),
                    _ => DateOp::Range(start, end),
                },
            });
        }

        if cmp_op.is_empty()
            && let Some((left, right)) = rest.split_once('-')
            && !left.is_empty()
            && !right.is_empty()
            && let (Some((min, _)), Some((_, max))) = (
                parse_date_span(left, now_sec),
                parse_date_span(right, now_sec),
            )
        {
            return Some(Self {
                op: DateOp::Range(min, max),
            });
        }

        None
    }
}

const RELATIVE_TIME_UNITS: &[(&[&str], i64)] = &[
    (&["years", "year"], 365 * 86400),
    (&["months", "month"], 30 * 86400),
    (&["weeks", "week"], 7 * 86400),
    (&["days", "day"], 86400),
    (&["hours", "hour"], 3600),
    (&["minutes", "minute", "mins", "min"], 60),
    (&["seconds", "second", "secs", "sec"], 1),
];

fn month_end_timestamp(year: i64, month: i64) -> i64 {
    if month == 12 {
        ymd_to_timestamp(year + 1, 1, 1)
    } else {
        ymd_to_timestamp(year, month + 1, 1)
    }
}

fn parse_date_span(s: &str, now_sec: i64) -> Option<(i64, i64)> {
    let s = s.trim().to_ascii_lowercase();
    let cur_days = now_sec.div_euclid(86400);
    let start_of_today = cur_days * 86400;

    match s.as_str() {
        "today" => return Some((start_of_today, start_of_today + 86400)),
        "yesterday" => return Some((start_of_today - 86400, start_of_today)),
        "mtd" => {
            let (cur_y, cur_m, _) = days_to_ymd(cur_days);
            let start = ymd_to_timestamp(cur_y, cur_m, 1);
            return Some((start, start_of_today + 86400));
        }
        "ytd" => {
            let (cur_y, _, _) = days_to_ymd(cur_days);
            let start = ymd_to_timestamp(cur_y, 1, 1);
            return Some((start, start_of_today + 86400));
        }
        "qtd" => {
            let (cur_y, cur_m, _) = days_to_ymd(cur_days);
            let q_month = match cur_m {
                1..=3 => 1,
                4..=6 => 4,
                7..=9 => 7,
                _ => 10,
            };
            let start = ymd_to_timestamp(cur_y, q_month, 1);
            return Some((start, start_of_today + 86400));
        }
        _ => {}
    }

    let month_idx = match s.as_str() {
        "january" | "jan" => Some(1),
        "february" | "feb" => Some(2),
        "march" | "mar" => Some(3),
        "april" | "apr" => Some(4),
        "may" => Some(5),
        "june" | "jun" => Some(6),
        "july" | "jul" => Some(7),
        "august" | "aug" => Some(8),
        "september" | "sep" | "sept" => Some(9),
        "october" | "oct" => Some(10),
        "november" | "nov" => Some(11),
        "december" | "dec" => Some(12),
        _ => None,
    };
    if let Some(m) = month_idx {
        let (cur_y, _, _) = days_to_ymd(cur_days);
        let start = ymd_to_timestamp(cur_y, m, 1);
        return Some((start, month_end_timestamp(cur_y, m)));
    }

    let weekday_idx = match s.as_str() {
        "monday" | "mon" => Some(1),
        "tuesday" | "tue" => Some(2),
        "wednesday" | "wed" => Some(3),
        "thursday" | "thu" => Some(4),
        "friday" | "fri" => Some(5),
        "saturday" | "sat" => Some(6),
        "sunday" | "sun" => Some(7),
        _ => None,
    };
    if let Some(target_wd) = weekday_idx {
        let cur_wd = (cur_days + 3).rem_euclid(7) + 1;
        let diff = target_wd - cur_wd;
        let start = start_of_today + diff * 86400;
        return Some((start, start + 86400));
    }

    for (suffixes, secs_per_unit) in RELATIVE_TIME_UNITS.iter().copied() {
        if let Some(n_str) = suffixes.iter().find_map(|suffix| s.strip_suffix(suffix)) {
            let n: i64 = n_str.trim().parse().ok()?;
            let delta = (n >= 0).then(|| n.checked_mul(secs_per_unit)).flatten()?;
            return Some((now_sec.checked_sub(delta)?, now_sec));
        }
    }

    if let Some((m_str, y_str)) = s.split_once('/')
        && let (Some(m), Some(y)) = (
            parse_ascii_digits(m_str.trim()),
            parse_ascii_digits(y_str.trim()),
        )
        && (1..=12).contains(&m)
        && (1601..=9999).contains(&y)
    {
        let start = ymd_to_timestamp(y, m, 1);
        return Some((start, month_end_timestamp(y, m)));
    }

    if s.len() == 7 && s.as_bytes()[4] == b'-' {
        let year = parse_ascii_digits(&s[0..4])?;
        let month = parse_ascii_digits(&s[5..7])?;
        if (1601..=9999).contains(&year) && (1..=12).contains(&month) {
            let start = ymd_to_timestamp(year, month, 1);
            return Some((start, month_end_timestamp(year, month)));
        }
    }

    if s.len() == 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        let year = parse_ascii_digits(&s[0..4])?;
        let month = parse_ascii_digits(&s[5..7])?;
        let day = parse_ascii_digits(&s[8..10])?;
        if (1601..=9999).contains(&year)
            && days_in_month(year, month).is_some_and(|max_day| (1..=max_day).contains(&day))
        {
            let start = ymd_to_timestamp(year, month, day);
            return Some((start, start + 86400));
        }
    }

    if s.len() == 6
        && let (Some(yy), Some(month), Some(day)) = (
            parse_ascii_digits(&s[0..2]),
            parse_ascii_digits(&s[2..4]),
            parse_ascii_digits(&s[4..6]),
        )
    {
        let year = if yy >= 70 { 1900 + yy } else { 2000 + yy };
        if days_in_month(year, month).is_some_and(|max_day| (1..=max_day).contains(&day)) {
            let start = ymd_to_timestamp(year, month, day);
            return Some((start, start + 86400));
        }
    }

    if s.len() == 4
        && let Some(year) = parse_ascii_digits(&s)
        && (1601..=9999).contains(&year)
    {
        let start = ymd_to_timestamp(year, 1, 1);
        let end = ymd_to_timestamp(year + 1, 1, 1);
        return Some((start, end));
    }

    if s.len() == 2
        && let Some(yy) = parse_ascii_digits(&s)
    {
        let year = if yy >= 70 { 1900 + yy } else { 2000 + yy };
        let start = ymd_to_timestamp(year, 1, 1);
        let end = ymd_to_timestamp(year + 1, 1, 1);
        return Some((start, end));
    }

    None
}

fn parse_ascii_digits(s: &str) -> Option<i64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn days_in_month(year: i64, month: i64) -> Option<i64> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => Some(if is_leap_year(year) { 29 } else { 28 }),
        _ => None,
    }
}

fn is_leap_year(year: i64) -> bool {
    let year = year.unsigned_abs();
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_to_ymd(mut days: i64) -> (i64, i64, i64) {
    let mut year = 1970;
    loop {
        let leap = is_leap_year(year);
        let days_in_year = if leap { 366 } else { 365 };
        if days >= days_in_year {
            days -= days_in_year;
            year += 1;
        } else if days < 0 {
            year -= 1;
            let leap_prev = is_leap_year(year);
            days += if leap_prev { 366 } else { 365 };
        } else {
            break;
        }
    }
    let leap = is_leap_year(year);
    let days_in_months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1;
    for &dim in &days_in_months {
        if days >= dim {
            days -= dim;
            month += 1;
        } else {
            break;
        }
    }
    let day = days + 1;
    (year, month, day)
}

fn ymd_to_timestamp(year: i64, month: i64, day: i64) -> i64 {
    let mut total_days = (year - 1970) * 365 + (year - 1969).div_euclid(4)
        - (year - 1901).div_euclid(100)
        + (year - 1601).div_euclid(400);
    let days_in_month = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let is_leap = is_leap_year(year);

    for m in 1..month {
        total_days += days_in_month[(m - 1) as usize];
        if m == 2 && is_leap {
            total_days += 1;
        }
    }
    total_days += day - 1;
    total_days * 86400
}

#[cfg(test)]
#[path = "../../tests/cairn-core/filter/tests.rs"]
mod tests;
