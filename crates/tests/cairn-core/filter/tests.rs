// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn test_date_filter_parsing() {
    let f = DateFilter::parse("today");
    assert!(f.is_some());

    assert!(DateFilter::parse("2years").is_some());
    assert!(DateFilter::parse("3months").is_some());
    assert!(DateFilter::parse("4weeks").is_some());
    assert!(DateFilter::parse("5days").is_some());
    assert!(DateFilter::parse("6hours").is_some());
    assert!(DateFilter::parse("10minutes").is_some());
    assert!(DateFilter::parse("30seconds").is_some());

    let f_my = DateFilter::parse("07/2026").unwrap();
    let ts_july = ymd_to_timestamp(2026, 7, 15);
    let ts_aug = ymd_to_timestamp(2026, 8, 15);
    assert!(f_my.matches(ts_july));
    assert!(!f_my.matches(ts_aug));

    let f_yymmdd = DateFilter::parse("260702").unwrap();
    let july_2_midnight_utc = 1_782_950_400;
    assert!(!f_yymmdd.matches(july_2_midnight_utc - 1));
    assert!(f_yymmdd.matches(july_2_midnight_utc));
    assert!(f_yymmdd.matches(july_2_midnight_utc + 86_399));
    assert!(!f_yymmdd.matches(july_2_midnight_utc + 86_400));

    assert!(DateFilter::parse("january").is_some());
    assert!(DateFilter::parse("december").is_some());
    assert!(DateFilter::parse("monday").is_some());
    assert!(DateFilter::parse("friday").is_some());

    assert!(DateFilter::parse("mtd").is_some());
    assert!(DateFilter::parse("ytd").is_some());
    assert!(DateFilter::parse("qtd").is_some());

    let f_gte = DateFilter::parse(">=07/2026").unwrap();
    assert!(f_gte.matches(ymd_to_timestamp(2026, 7, 1)));
    assert!(f_gte.matches(ymd_to_timestamp(2026, 8, 1)));
    assert!(!f_gte.matches(ymd_to_timestamp(2026, 6, 30)));

    let f_gt = DateFilter::parse(">2026").unwrap();
    assert!(!f_gt.matches(ymd_to_timestamp(2026, 5, 1)));
    assert!(!f_gt.matches(ymd_to_timestamp(2026, 12, 31)));
    assert!(f_gt.matches(ymd_to_timestamp(2027, 1, 1)));

    let f_lt = DateFilter::parse("<07/2026").unwrap();
    let f_lte = DateFilter::parse("<=07/2026").unwrap();
    let last_second = ymd_to_timestamp(2026, 8, 1) - 1;
    assert!(!f_lt.matches(ymd_to_timestamp(2026, 7, 1)));
    assert!(f_lt.matches(ymd_to_timestamp(2026, 6, 30)));
    assert!(!f_lt.matches(last_second));
    assert!(f_lte.matches(last_second));
    assert!(!f_lte.matches(ymd_to_timestamp(2026, 8, 1)));

    let f_neq = DateFilter::parse("!=07/2026").unwrap();
    assert!(f_neq.matches(ymd_to_timestamp(2026, 6, 30)));
    assert!(!f_neq.matches(ymd_to_timestamp(2026, 7, 15)));
    assert!(f_neq.matches(ymd_to_timestamp(2026, 8, 1)));

    let f_month_exact = DateFilter::parse("07/2026").unwrap();
    assert!(f_month_exact.matches(ymd_to_timestamp(2026, 7, 31) + 86399));
    assert!(!f_month_exact.matches(ymd_to_timestamp(2026, 8, 1)));

    let f_range_dash = DateFilter::parse("2025-2026").unwrap();
    assert!(f_range_dash.matches(ymd_to_timestamp(2025, 6, 1)));
    assert!(f_range_dash.matches(ymd_to_timestamp(2026, 6, 1)));
    assert!(!f_range_dash.matches(ymd_to_timestamp(2027, 1, 1)));

    let (s99, _) = parse_date_span("990702", 0).unwrap();
    assert_eq!(s99, ymd_to_timestamp(1999, 7, 2));

    let unix_sec = ymd_to_timestamp(2025, 7, 1) + 3600;
    let ft = unix_sec * 10_000_000 + 116444736000000000;
    let f_filetime = DateFilter::parse("2025-07-01").unwrap();
    assert!(f_filetime.matches(unix_sec));
    assert!(f_filetime.matches(ft));
}

#[test]
fn rejects_non_finite_sizes_durations_and_out_of_range_dates() {
    assert!(SizeFilter::parse("NaN").is_none());
    assert!(SizeFilter::parse("inf").is_none());
    assert!(SizeFilter::parse("-5mb").is_none());
    assert!(parse_duration_filter("inf").is_none());
    assert!(parse_duration_filter("NaNs").is_none());
    assert!(parse_framerate_filter("inf").is_none());
    assert!(SizeFilter::parse("18446744073709551616b").is_none());
    assert_eq!(
        SizeFilter::parse("18446744073709551615b"),
        Some(SizeFilter {
            op: SizeOp::Eq(u64::MAX)
        })
    );
    assert!(finite_scaled_u64(u64::MAX as f64, 1.0).is_none());
    assert!(finite_scaled_u64((u64::MAX as f64) - 2048.0, 1.0).is_some());

    assert!(parse_date_span("0000-01-01", 0).is_none());
    assert!(parse_date_span("999999999999years", 1_000_000_000).is_none());
    assert_eq!(
        ymd_to_timestamp(1968, 3, 1) - ymd_to_timestamp(1968, 2, 28),
        2 * 86400
    );
    assert_eq!(
        ymd_to_timestamp(1900, 3, 1) - ymd_to_timestamp(1900, 2, 28),
        86400
    );
}

#[test]
fn duration_units_use_an_explicit_vocabulary() {
    assert_eq!(parse_duration_ms("500ms"), Some(500));
    assert_eq!(parse_duration_ms("2m"), Some(120_000));
    assert_eq!(parse_duration_ms("1h30m15s"), Some(5_415_000));
    assert_eq!(parse_duration_ms("1hour30minutes"), Some(5_400_000));
    assert_eq!(parse_duration_ms("90"), Some(90_000));
    assert_eq!(parse_duration_ms("1m500ms"), None);
    assert_eq!(parse_duration_ms("1x"), None);
    assert_eq!(parse_duration_ms("1sfoo"), None);
    assert_eq!(parse_duration_ms("1m1m"), None);
    assert_eq!(parse_duration_ms("30s1m"), None);
    assert_eq!(parse_duration_ms("1w"), None);
}

#[test]
fn date_parsing_validates_days_and_year_month_first() {
    assert!(DateFilter::parse("2026-02-31").is_none());
    assert!(DateFilter::parse("2025-02-29").is_none());
    assert!(DateFilter::parse("2024-02-29").is_some());
    assert!(DateFilter::parse("260231").is_none());
    assert!(DateFilter::parse("2025-+1").is_none());
    assert!(DateFilter::parse("2025-01-+1").is_none());
    assert!(DateFilter::parse("+1/2025").is_none());

    let january = DateFilter::parse("2025-01").unwrap();
    assert!(january.matches(ymd_to_timestamp(2025, 1, 15)));
    assert!(!january.matches(ymd_to_timestamp(2025, 2, 1)));
    assert!(!january.matches(ymd_to_timestamp(2024, 12, 31)));
}
