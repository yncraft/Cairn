// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::filter::{DateOp, SizeOp};
use std::collections::BTreeMap;

#[test]
fn test_modifiers_and_functions() {
    let term = bare("case:ext:rs;toml");
    assert!(term.case_sensitive);
    assert_eq!(term.ext_filter, vec!["rs", "toml"]);

    let term2 = bare("path:\"System32\\\"");
    assert!(term2.match_path);
    assert!(term2.folder_only);
}

#[test]
fn test_content_query_extraction_and_stripping() {
    let q = parse_query("ext:md content:架构");
    assert_eq!(q.extract_content_queries(), vec!["架构"]);
    let stripped = q.strip_content_queries().unwrap();
    match stripped {
        QueryExpr::Term(t) => {
            assert_eq!(t.ext_filter, vec!["md"]);
            assert!(t.content_query.is_none());
        }
        _ => panic!("Expected single stripped Term"),
    }

    let q_only = parse_query("content:架构");
    assert_eq!(q_only.extract_content_queries(), vec!["架构"]);
    assert!(q_only.strip_content_queries().is_none());

    let q_angle = parse_query("content:<abc 123>");
    assert_eq!(q_angle.extract_content_queries(), vec!["abc 123"]);
    assert!(q_angle.strip_content_queries().is_none());
}

#[test]
fn content_term_count_counts_every_occurrence() {
    let terms = |n: usize| {
        (0..n)
            .map(|i| format!("content:t{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(parse_query(&terms(16)).content_term_count(), 16);
    assert_eq!(parse_query(&terms(17)).content_term_count(), 17);
    assert_eq!(
        parse_query("content:a|<content:b content:c>").content_term_count(),
        3
    );
    assert_eq!(parse_query("!content:a content:a").content_term_count(), 2);
    assert_eq!(
        parse_query("ext:md size:>1mb report").content_term_count(),
        0
    );
    assert_eq!(parse_query("").content_term_count(), 0);

    let content = QueryDefaults {
        content: true,
        ..Default::default()
    };
    assert_eq!(parse_query_with("a b", &content).content_term_count(), 2);
}

#[test]
fn child_filter_count_counts_distinct_patterns() {
    assert_eq!(
        parse_query("child:a child:a child:b").child_filter_count(),
        2
    );
    let distinct = |n: usize| {
        (0..n)
            .map(|i| format!("child:t{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(parse_query(&distinct(8)).child_filter_count(), 8);
    assert_eq!(parse_query(&distinct(9)).child_filter_count(), 9);
    assert_eq!(
        parse_query("child:a childcount:>1 empty:").child_filter_count(),
        1
    );
    assert_eq!(parse_query("ext:md report").child_filter_count(), 0);
}

#[test]
fn pure_content_disjunction_accepts_only_content_only_or_shapes() {
    assert_eq!(
        parse_query("content:a|content:b").pure_content_disjunction(),
        Some(vec!["a".to_string(), "b".to_string()])
    );
    assert_eq!(
        parse_query("content:a|content:b|content:c").pure_content_disjunction(),
        Some(vec!["a".to_string(), "b".to_string(), "c".to_string()])
    );
    let content = QueryDefaults {
        content: true,
        ..Default::default()
    };
    assert_eq!(
        parse_query_with("a|b", &content).pure_content_disjunction(),
        Some(vec!["a".to_string(), "b".to_string()])
    );

    for query in [
        "content:a",
        "content:a content:b",
        "content:a|ext:md",
        "content:a|!content:b",
        "content:a|<content:b content:c>",
        "ext:md content:a|content:b",
        "content:a|content:",
        "content:a|report",
        "",
    ] {
        assert_eq!(
            parse_query(query).pure_content_disjunction(),
            None,
            "{query:?} is not a pure content disjunction"
        );
    }
}

#[test]
fn test_bare_gt_belongs_to_the_search_item() {
    assert_eq!(
        size_op(&parse_query("size:>10mb")),
        Some(SizeOp::Gt(10 << 20))
    );
    assert_eq!(
        size_op(&parse_query("size:>=1mb")),
        Some(SizeOp::Gte(1 << 20))
    );
    assert_eq!(size_op(&parse_query("size:!=1kb")), Some(SizeOp::Neq(1024)));
    assert_eq!(
        size_op(&parse_query("size:<1mb")),
        Some(SizeOp::Lt(1 << 20))
    );
    assert_eq!(size_op(&parse_query("size:<=1kb")), Some(SizeOp::Lte(1024)));
    assert!(
        !parse_query("size:>10mb").is_empty(),
        "a parsed function item is not an empty query"
    );

    let dm = term_of(&parse_query("dm:>2026")).dm_filter.clone();
    assert!(
        matches!(dm, Some(DateFilter { op: DateOp::Gt(_) })),
        "dm:>2026 lost its operator: {dm:?}"
    );
    let dc = term_of(&parse_query("dc:>2026")).dc_filter.clone();
    assert!(
        matches!(dc, Some(DateFilter { op: DateOp::Gt(_) })),
        "dc:>2026 lost its operator: {dc:?}"
    );

    match parse_query("size:>1mb ext:md") {
        QueryExpr::And(subs) => {
            assert_eq!(subs.len(), 2);
            assert_eq!(size_op(&subs[0]), Some(SizeOp::Gt(1 << 20)));
            assert_eq!(term_of(&subs[1]).ext_filter, vec!["md".to_string()]);
        }
        other => panic!("Expected And of two terms, got {other:?}"),
    }

    assert_eq!(term_of(&parse_query("a>b")).text, "a>b");
}

#[test]
fn test_gt_still_closes_an_open_group() {
    match parse_query("<foo bar> size:>1mb") {
        QueryExpr::And(ref subs) => {
            assert_eq!(subs.len(), 2);
            match &subs[0] {
                QueryExpr::And(group) => {
                    assert_eq!(group.len(), 2);
                    assert_eq!(term_of(&group[0]).text, "foo");
                    assert_eq!(term_of(&group[1]).text, "bar");
                }
                other => panic!("Expected grouped And, got {other:?}"),
            }
            assert_eq!(size_op(&subs[1]), Some(SizeOp::Gt(1 << 20)));
        }
        other => panic!("Expected And expression, got {other:?}"),
    }

    assert!(matches!(
        parse_query("!<foo bar>"),
        QueryExpr::Not(inner) if matches!(&*inner, QueryExpr::And(g) if g.len() == 2)
    ));
    match parse_query("<a <b c> d>") {
        QueryExpr::And(subs) => assert_eq!(subs.len(), 3),
        other => panic!("Expected three top-level items, got {other:?}"),
    }

    match parse_query("<size:>1mb foo>") {
        QueryExpr::And(subs) => {
            assert!(!subs.is_empty());
            assert!(
                matches!(&subs[0], QueryExpr::Term(t) if t.match_nothing),
                "truncated function item must be unsatisfiable, got {:?}",
                subs[0]
            );
        }
        other => panic!("Expected And expression, got {other:?}"),
    }
}

fn bare(raw_token: &str) -> SearchTerm {
    parse_search_term(raw_token, &QueryDefaults::default(), &BTreeMap::new())
}

fn term_of(expr: &QueryExpr) -> &SearchTerm {
    match expr {
        QueryExpr::Term(t) => t,
        other => panic!("Expected a term, got {other:?}"),
    }
}

fn and_terms(expr: &QueryExpr) -> Vec<&SearchTerm> {
    match expr {
        QueryExpr::And(subs) => subs.iter().map(term_of).collect(),
        other => panic!("Expected And chain, got {other:?}"),
    }
}

#[test]
fn query_defaults_apply_to_grouped_negated_and_path_terms() {
    let path = QueryDefaults {
        match_path: true,
        ..Default::default()
    };
    let expr = parse_query_with("报告 季度", &path);
    let terms = and_terms(&expr);
    assert!(terms.iter().all(|t| t.match_path), "{terms:?}");

    let case = QueryDefaults {
        case_sensitive: true,
        ..Default::default()
    };
    match &parse_query_with("<报告 季度> size:>1mb", &case) {
        QueryExpr::And(subs) => match &subs[0] {
            QueryExpr::And(group) => {
                assert!(group.iter().all(|s| term_of(s).case_sensitive), "{group:?}");
            }
            other => panic!("Expected grouped And, got {other:?}"),
        },
        other => panic!("Expected And expression, got {other:?}"),
    }
    match &parse_query_with("!报告", &case) {
        QueryExpr::Not(inner) => assert!(term_of(inner).case_sensitive),
        other => panic!("Expected Not, got {other:?}"),
    }
}

#[test]
fn stated_modifiers_override_query_defaults() {
    let all_on = QueryDefaults {
        case_sensitive: true,
        whole_words: true,
        match_path: true,
        is_regex: true,
        content: true,
        ..Default::default()
    };
    let expr = parse_query_with("no-case:a no-whole-words:b no-path:c d", &all_on);
    let terms = and_terms(&expr);
    assert_eq!(terms.len(), 4);
    assert!(!terms[0].case_sensitive);
    assert!(!terms[1].whole_words);
    assert!(!terms[2].match_path);
    assert!(terms[3].case_sensitive && terms[3].whole_words && terms[3].match_path);
    assert!(terms[3].is_regex);

    let expr = parse_query_with("content:架构 notes", &all_on);
    match &expr {
        QueryExpr::And(subs) => {
            assert_eq!(term_of(&subs[0]).content_query.as_deref(), Some("架构"));
            assert_eq!(term_of(&subs[1]).content_query.as_deref(), Some("notes"));
        }
        other => panic!("Expected And chain, got {other:?}"),
    }

    let expr = parse_query("content:< needled >");
    assert_eq!(term_of(&expr).content_query.as_deref(), Some("needled"));

    let empty = parse_search_term("content:", &QueryDefaults::default(), &BTreeMap::new());
    assert!(empty.match_nothing);
    assert!(empty.content_query.is_none());

    let oversized_text = "a".repeat(MAX_CONTENT_TERM_BYTES + 1);
    let oversized = parse_search_term(
        &format!("content:{oversized_text}"),
        &QueryDefaults::default(),
        &BTreeMap::new(),
    );
    assert!(oversized.match_nothing);
    assert!(oversized.content_query.is_none());

    let content_defaults = QueryDefaults {
        content: true,
        ..Default::default()
    };
    let oversized = parse_search_term(&oversized_text, &content_defaults, &BTreeMap::new());
    assert!(oversized.match_nothing);
    assert!(oversized.content_query.is_none());

    let off = QueryDefaults::default();
    let expr = parse_query_with("case:a b", &off);
    let terms = and_terms(&expr);
    assert!(terms[0].case_sensitive);
    assert!(!terms[1].case_sensitive);
}

#[test]
fn content_default_moves_each_item_text_into_a_content_query() {
    let content = QueryDefaults {
        content: true,
        ..Default::default()
    };
    let expr = parse_query_with("报告 季度", &content);
    let terms = and_terms(&expr);
    assert_eq!(terms.len(), 2);
    assert_eq!(terms[0].content_query.as_deref(), Some("报告"));
    assert_eq!(terms[1].content_query.as_deref(), Some("季度"));
    for t in &terms {
        assert!(t.text.is_empty(), "{t:?} must not also constrain the name");
    }

    let expr = parse_query_with("ext:md 报告", &content);
    let terms = and_terms(&expr);
    assert_eq!(terms[0].ext_filter, vec!["md".to_string()]);
    assert!(terms[0].content_query.is_none());
    assert_eq!(terms[1].content_query.as_deref(), Some("报告"));
}

#[test]
fn attribute_defaults_are_a_top_level_constraint() {
    let both = QueryDefaults {
        exclude_hidden: true,
        exclude_system: true,
        ..Default::default()
    };
    let stripped = parse_query_with("content:架构", &both).strip_content_queries();
    assert!(
        matches!(stripped, Some(QueryExpr::Term(ref t)) if t.exclude_hidden && t.exclude_system),
        "attribute constraint must survive content stripping: {stripped:?}"
    );
}

fn size_op(expr: &QueryExpr) -> Option<SizeOp> {
    term_of(expr).size_filter.as_ref().map(|f| f.op.clone())
}

#[test]
fn deeply_nested_angle_groups_do_not_overflow_stack() {
    let deep = format!("{}foo{}", "<".repeat(512), ">".repeat(512));
    let parsed = parse_query(&deep);
    assert!(!parsed.is_empty());
}
