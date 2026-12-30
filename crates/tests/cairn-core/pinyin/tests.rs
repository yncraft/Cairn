// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn end_with_pinyin_keeps_transitions_after_a_full_syllable() {
    let opts = TextMatchOptions::default();
    assert!(pinyin_matches_anchored(
        "a\u{6587}\u{6069}",
        "awen",
        opts,
        false,
        true
    ));
    assert!(pinyin_matches_anchored(
        "a\u{6587}\u{6069}",
        "awen",
        opts,
        true,
        true
    ));
}

#[test]
fn case_sensitive_pinyin_still_matches_syllables_case_insensitively() {
    let opts = TextMatchOptions {
        case_sensitive: true,
        ..TextMatchOptions::default()
    };
    assert!(pinyin_matches_anchored(
        "\u{6587}\u{6863}",
        "WENDANG",
        opts,
        false,
        false
    ));
    assert!(!pinyin_matches_anchored("ABC", "abc", opts, false, false));
}
