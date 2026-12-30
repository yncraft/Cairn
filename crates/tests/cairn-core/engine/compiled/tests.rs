// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn invalid_regex_marks_only_non_pinyin_terms_match_nothing() {
    use crate::syntax::SearchTerm;

    let plain = CompiledTermPlan::compile(&SearchTerm {
        text: "[".to_string(),
        is_regex: true,
        ..Default::default()
    });
    assert!(plain.term.match_nothing, "invalid regex matches nothing");

    let pinyin = CompiledTermPlan::compile(&SearchTerm {
        text: "[".to_string(),
        is_regex: true,
        pinyin: true,
        ..Default::default()
    });
    assert!(
        !pinyin.term.match_nothing,
        "pinyin terms keep matching when the regex is invalid"
    );
    assert!(
        pinyin.regex.is_none(),
        "pinyin terms skip regex compilation"
    );
}
