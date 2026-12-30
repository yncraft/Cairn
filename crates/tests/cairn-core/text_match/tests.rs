// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn glob_metacharacters_survive_punctuation_folding() {
    let opts = TextMatchOptions {
        case_sensitive: false,
        ignore_punctuation: true,
        ignore_whitespace: false,
        ignore_diacritics: false,
    };
    assert_eq!(normalize_for_match("*.txt", opts), "*txt");
    assert_eq!(normalize_for_match("foo?", opts), "foo?");
}

#[test]
fn diacritics_and_punctuation_folding() {
    let opts = TextMatchOptions {
        case_sensitive: false,
        ignore_punctuation: true,
        ignore_whitespace: true,
        ignore_diacritics: true,
    };
    assert_eq!(
        normalize_for_match("Café — Résumé_01", opts),
        "caferesume01"
    );
    assert_eq!(normalize_for_match("c\u{0301}a\u{0302}fe", opts), "cafe");

    let keep_diac = TextMatchOptions {
        ignore_diacritics: false,
        ..Default::default()
    };
    assert_ne!(
        normalize_for_match("Café", keep_diac),
        normalize_for_match("Cafe", keep_diac)
    );
}
