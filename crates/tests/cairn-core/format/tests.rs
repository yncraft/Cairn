// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{format_count, format_size_bytes};

#[test]
fn sizes_format_with_binary_units() {
    assert_eq!(format_size_bytes(0), "0 B");
    assert_eq!(format_size_bytes(1023), "1023 B");
    assert_eq!(format_size_bytes(1536), "1.5 KB");
    assert_eq!(format_size_bytes(5 * 1024 * 1024), "5.0 MB");
    assert_eq!(format_size_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    assert_eq!(format_size_bytes(2 * 1024 * 1024 * 1024 * 1024), "2.00 TB");
}
#[test]
fn counts_are_grouped_in_threes() {
    assert_eq!(format_count(0), "0");
    assert_eq!(format_count(999), "999");
    assert_eq!(format_count(1_000), "1,000");
    assert_eq!(format_count(1_234_567), "1,234,567");
}
