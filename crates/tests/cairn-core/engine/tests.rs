// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::arena::NamePool;
use crate::path_cache::{DirectoryPathCache, root_path_for_drive};
use crate::property_store::{PropertySideTables, SourceId};
use crate::query::{QueryPolicy, SourceView};

fn matching_rows(
    records: &[FileRecord],
    arena: &NamePool,
    path_cache: &DirectoryPathCache,
    expr: &QueryExpr,
    cancel: &CancellationToken,
) -> Vec<u32> {
    let root = root_path_for_drive('C');
    let properties = PropertySideTables::disabled();
    let view = SourceView {
        source_id: SourceId::for_drive('C').expect("drive source id"),
        root_prefix: &root,
        records,
        arena,
        path_cache,
        generation: 0,
    };
    let policy = QueryPolicy {
        skip_sort: true,
        ..Default::default()
    };
    crate::query::execute_query(&view, &properties, expr, &policy, cancel).rows
}

#[test]
fn test_glob_matching() {
    assert!(glob_match("*.rs", "main.rs", false));
    assert!(glob_match("cairn_*", "cairn_core", false));
    assert!(!glob_match("*.txt", "main.rs", false));

    assert!(glob_match("?", "中", false));
    assert!(glob_match("??", "中国", false));
    assert!(!glob_match("?", "中国", false));
    assert!(glob_match("文?.*", "文件.docx", false));

    assert!(!glob_match("*.rs", r"C:\dir\main.rs", false));
    assert!(glob_match(r"**\*.rs", r"C:\dir\main.rs", false));
    assert!(glob_match(r"C:\*\main.rs", r"C:\dir\main.rs", false));
}

#[test]
fn glob_matching_stays_linear_for_star_chains() {
    let pattern = "*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*b";
    let mut text = "a".repeat(400);
    assert!(!glob_match(pattern, &text, false));
    text.push('b');
    assert!(glob_match(pattern, &text, false));
}

#[test]
fn test_start_with_and_end_with_unicode_safety() {
    use crate::syntax::SearchTerm;

    let check = |target: &str, term: SearchTerm| {
        let plan = CompiledTermPlan::compile(&term);
        match_compiled_text(target, None, &plan)
    };

    assert!(!check(
        "中文测试.txt",
        SearchTerm {
            text: "a".to_string(),
            start_with: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(check(
        "中文测试.txt",
        SearchTerm {
            text: "中".to_string(),
            start_with: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(!check(
        "文件.测试",
        SearchTerm {
            text: "a".to_string(),
            end_with: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(check(
        "文件.测试",
        SearchTerm {
            text: "试".to_string(),
            end_with: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(check(
        "Тест_123.txt",
        SearchTerm {
            text: "тест".to_string(),
            start_with: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(check(
        "123_Тест",
        SearchTerm {
            text: "тест".to_string(),
            end_with: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(check(
        "Документ Тест 2026",
        SearchTerm {
            text: "тест".to_string(),
            whole_words: true,
            case_sensitive: false,
            ..Default::default()
        },
    ));

    assert!(check(
        r"C:\École\notes.txt",
        SearchTerm {
            text: "école".to_string(),
            case_sensitive: false,
            ..Default::default()
        },
    ));
}

#[test]
fn test_content_query_does_not_falsely_match_all_files() {
    use crate::syntax::parse_query;

    let mut pool = NamePool::default();
    let (name_offset, name_len, ext_offset) = pool.insert("readme.md");

    let records = vec![FileRecord {
        frn: 100,
        parent_idx: FileRecord::ROOT_PARENT,
        name_offset,
        name_len,
        ext_offset,
        volume_id: 2,
        flags: 0,
        size: 1024,
        modified_ts: 1000,
        created_ts: 1000,
    }];

    let path_cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();

    let q_content = parse_query("content:架构");
    let matches = matching_rows(&records, &pool, &path_cache, &q_content, &cancel);
    assert_eq!(
        matches.len(),
        0,
        "content: query must not match files when content search is not evaluated"
    );

    let q_combined = parse_query("ext:md content:架构");
    let matches_combined = matching_rows(&records, &pool, &path_cache, &q_combined, &cancel);
    assert_eq!(
        matches_combined.len(),
        0,
        "ext:md content:架构 must not falsely match readme.md without content hit"
    );

    let q_ext = parse_query("ext:md");
    let matches_ext = matching_rows(&records, &pool, &path_cache, &q_ext, &cancel);
    assert_eq!(matches_ext.len(), 1);

    let q_name = parse_query("readme");
    let matches_name = matching_rows(&records, &pool, &path_cache, &q_name, &cancel);
    assert_eq!(matches_name.len(), 1);
}

#[test]
fn content_terms_follow_boolean_negation_through_a_hit_resolver() {
    use crate::syntax::parse_query;

    let mut pool = NamePool::default();
    let (note_off, note_len, note_ext) = pool.insert("note.txt");
    let (report_off, report_len, report_ext) = pool.insert("report.txt");

    let records = vec![
        FileRecord {
            frn: 101,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: note_off,
            name_len: note_len,
            ext_offset: note_ext,
            volume_id: 2,
            flags: 0,
            size: 1,
            modified_ts: 1,
            created_ts: 1,
        },
        FileRecord {
            frn: 102,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: report_off,
            name_len: report_len,
            ext_offset: report_ext,
            volume_id: 2,
            flags: 0,
            size: 1,
            modified_ts: 1,
            created_ts: 1,
        },
    ];
    let path_cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();
    let root = root_path_for_drive('C');
    let props = PropertySideTables::disabled();
    let view = SourceView {
        source_id: SourceId::for_drive('C').unwrap(),
        root_prefix: &root,
        records: &records,
        arena: &pool,
        path_cache: &path_cache,
        generation: 0,
    };

    let content_hits = |term: &str, idx| term == "needle" && idx == 0;
    let policy = QueryPolicy {
        sort: crate::sort::SortSpec::default(),
        content_hit: Some(&content_hits),
        skip_sort: false,
        presorted_order: None,
    };

    let query = parse_query("!content:needle");
    let matched = crate::query::execute_query(&view, &props, &query, &policy, &cancel).rows;
    assert_eq!(
        matched,
        vec![1],
        "a negated content term must exclude exactly its hits"
    );
}

#[test]
fn test_prefix_and_suffix_word_boundary_matching() {
    use crate::syntax::parse_query;

    let mut pool = NamePool::default();
    let (n1, l1, e1) = pool.insert("cairn-core.rs");
    let (n2, l2, e2) = pool.insert("中文_测试.txt");

    let records = vec![
        FileRecord {
            frn: 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: n1,
            name_len: l1,
            ext_offset: e1,
            volume_id: 2,
            flags: 0,
            size: 100,
            modified_ts: 1000,
            created_ts: 1000,
        },
        FileRecord {
            frn: 2,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: n2,
            name_len: l2,
            ext_offset: e2,
            volume_id: 2,
            flags: 0,
            size: 100,
            modified_ts: 1000,
            created_ts: 1000,
        },
    ];

    let path_cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();

    let q_pref1 = parse_query("prefix:cair");
    let m1 = matching_rows(&records, &pool, &path_cache, &q_pref1, &cancel);
    assert_eq!(m1, vec![0]);

    let q_pref2 = parse_query("prefix:cor");
    let m2 = matching_rows(&records, &pool, &path_cache, &q_pref2, &cancel);
    assert_eq!(m2, vec![0]);

    let q_pref_mid = parse_query("prefix:air");
    let m_mid = matching_rows(&records, &pool, &path_cache, &q_pref_mid, &cancel);
    assert_eq!(m_mid.len(), 0);

    let q_suff1 = parse_query("suffix:rn");
    let s1 = matching_rows(&records, &pool, &path_cache, &q_suff1, &cancel);
    assert_eq!(s1, vec![0]);

    let q_suff2 = parse_query("suffix:ore");
    let s2 = matching_rows(&records, &pool, &path_cache, &q_suff2, &cancel);
    assert_eq!(s2, vec![0]);

    let q_suff_mid = parse_query("suffix:ai");
    let s_mid = matching_rows(&records, &pool, &path_cache, &q_suff_mid, &cancel);
    assert_eq!(s_mid.len(), 0);

    let q_zh_pref = parse_query("prefix:测");
    let m_zh = matching_rows(&records, &pool, &path_cache, &q_zh_pref, &cancel);
    assert_eq!(m_zh, vec![1]);

    let q_zh_suff = parse_query("suffix:试");
    let s_zh = matching_rows(&records, &pool, &path_cache, &q_zh_suff, &cancel);
    assert_eq!(s_zh, vec![1]);
}

fn records_of(names: &[&'static str]) -> (NamePool, Vec<FileRecord>) {
    let mut pool = NamePool::with_capacity(4096);
    let mut records = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let (name_offset, name_len, ext_offset) = pool.insert(name);
        records.push(FileRecord {
            frn: i as u64 + 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 2,
            flags: 0,
            size: 10,
            modified_ts: 1000,
            created_ts: 1000,
        });
    }
    (pool, records)
}

#[test]
fn invalid_regex_term_composes_with_boolean_operators() {
    use crate::syntax::parse_query;

    let (pool, records) = records_of(&["report.log", "notes.txt"]);
    let path_cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();

    let or_hits = matching_rows(
        &records,
        &pool,
        &path_cache,
        &parse_query("regex:[ | report"),
        &cancel,
    );
    assert_eq!(or_hits, vec![0], "the valid OR branch still hits");

    let and_hits = matching_rows(
        &records,
        &pool,
        &path_cache,
        &parse_query("regex:[ report"),
        &cancel,
    );
    assert!(and_hits.is_empty(), "an invalid AND term matches nothing");

    let not_hits = matching_rows(
        &records,
        &pool,
        &path_cache,
        &parse_query("!regex:["),
        &cancel,
    );
    assert_eq!(
        not_hits,
        vec![0, 1],
        "a negated invalid term matches everything"
    );
}

#[test]
fn test_attribute_defaults_filter_records() {
    use crate::syntax::{QueryDefaults, parse_query_with};

    let names = ["plain.txt", "secret.txt", "boot.ini", "windows.ini"];
    let (pool, mut records) = records_of(&names);
    records[1].flags |= crate::model::FLAG_HIDDEN;
    records[2].flags |= crate::model::FLAG_SYSTEM;
    records[3].flags |= crate::model::FLAG_HIDDEN | crate::model::FLAG_SYSTEM;
    let path_cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();

    let run = |query: &str, defaults: &QueryDefaults| {
        let expr = parse_query_with(query, defaults);
        matching_rows(&records, &pool, &path_cache, &expr, &cancel)
    };

    let off = QueryDefaults::default();
    assert_eq!(
        run("", &off),
        vec![0, 1, 2, 3],
        "defaults off must not narrow"
    );
    assert_eq!(run("txt", &off), vec![0, 1], "defaults off must not narrow");

    let hidden = QueryDefaults {
        exclude_hidden: true,
        ..Default::default()
    };
    assert_eq!(run("txt", &hidden), vec![0], "hidden records must drop out");
    assert_eq!(
        run("", &hidden),
        vec![0, 2],
        "hidden records must drop out of an empty query"
    );

    let system = QueryDefaults {
        exclude_system: true,
        ..Default::default()
    };
    assert_eq!(run("", &system), vec![0, 1], "system records must drop out");

    let both = QueryDefaults {
        exclude_hidden: true,
        exclude_system: true,
        ..Default::default()
    };
    assert_eq!(run("", &both), vec![0], "only the plain record survives");

    assert_eq!(
        run("!plain", &hidden),
        vec![2],
        "negation must not flip the attribute filter open"
    );

    assert!(!records[0].is_hidden() && !records[0].is_system());
}

#[test]
fn glob_and_affix_queries_match_unicode_separators_and_case_edges() {
    use crate::syntax::parse_query;

    let names = [
        "main.rs",
        "MAIN.RS",
        "中文模块.rs",
        r"sub\fake.rs",
        "cairn_core.rs",
        "my_cairn_lib.txt",
        "build_step.log",
        "报告.LOG",
        "\u{212A}mid\u{212A}",
        "main.rİ",
        "main.rK",
        "Exact.TXT",
        "dir",
        "nested.rs",
    ];
    let (pool, mut records) = records_of(&names);
    records[0].size = 2 * 1024 * 1024;
    records[4].size = 3 * 1024 * 1024;
    records[5].flags |= crate::model::FLAG_TOMBSTONE;
    records[12].flags |= crate::model::FLAG_DIRECTORY;
    records[13].parent_idx = 12;
    let path_cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();

    let run = |q: &str| {
        let expr = parse_query(q);
        matching_rows(&records, &pool, &path_cache, &expr, &cancel)
    };

    assert_eq!(run("*.rs"), vec![0, 1, 2, 4, 13]);
    assert_eq!(run("**.rs"), vec![0, 1, 2, 3, 4, 13]);
    assert_eq!(run(r"**\dir\*.rs"), vec![13]);
    assert_eq!(run(r"**\*.rs"), vec![0, 1, 2, 3, 4, 13]);
    assert_eq!(run("case:*.RS"), vec![1]);
    assert_eq!(run("cairn_*"), vec![4]);
    assert_eq!(run("cairn_*.rs"), vec![4]);
    assert_eq!(run("*cairn*"), vec![4]);
    assert_eq!(run("$:log"), vec![6, 7]);
    assert_eq!(run("^:build"), vec![6]);
    assert_eq!(run("$:k"), vec![8, 10]);
    assert_eq!(run("^:k"), vec![8]);
    assert_eq!(run("*.ri"), vec![9]);
    assert_eq!(run("*.rk"), vec![10]);
    assert_eq!(run("wfn:exact.txt"), vec![11]);
    assert_eq!(run("size:>1mb"), vec![0, 4]);
    assert_eq!(run("regex:^cairn_.*[.]rs$"), vec![4]);
    assert_eq!(run("regex:^CAIRN_.*[.]RS$"), vec![4]);
    assert_eq!(run("case:regex:^CAIRN_.*[.]RS$"), Vec::<u32>::new());
    assert_eq!(run("pinyin:zg"), Vec::<u32>::new());
    assert_eq!(run("pinyin:zwmk"), vec![2]);
}
