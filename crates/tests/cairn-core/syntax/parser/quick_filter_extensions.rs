// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn an_override_replaces_the_built_in_list_for_that_macro_only() {
    let mut overrides = BTreeMap::new();
    overrides.insert("audio".to_string(), "cstm".to_string());
    let term = parse_search_term("audio:", &QueryDefaults::default(), &overrides);
    assert_eq!(term.ext_filter, vec!["cstm".to_string()]);

    let untouched = parse_search_term("video:", &QueryDefaults::default(), &overrides);
    assert!(
        untouched.ext_filter.iter().any(|ext| ext == "mp4"),
        "macros outside the map keep their built-in list"
    );
}

#[test]
fn an_empty_map_answers_the_built_in_lists() {
    let term = parse_search_term("zip:", &QueryDefaults::default(), &BTreeMap::new());
    assert!(term.ext_filter.iter().any(|ext| ext == "7z"));
}

#[test]
fn an_unknown_macro_stays_ordinary_text_even_when_a_map_is_present() {
    let mut overrides = BTreeMap::new();
    overrides.insert("audio".to_string(), "cstm".to_string());
    let expr = parse_query_with_extensions("foo:bar", &QueryDefaults::default(), &overrides);
    assert_eq!(
        expr.collect_highlight_terms(),
        ["foo:bar"],
        "the unknown prefix survives as ordinary search text"
    );
}
