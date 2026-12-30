// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::arena::NamePool;
use crate::model::FileRecord;
use crate::path_cache::DirectoryPathCache;
use crate::property_store::SourceId;

#[test]
fn precomputation_budget_falls_back_without_allocating_term_matches() {
    let mut arena = NamePool::default();
    let (foo_off, foo_len, foo_ext) = arena.insert("foo");
    let (file_off, file_len, file_ext) = arena.insert("report.txt");
    let record =
        |frn: u64, parent_idx: u32, offset: u32, len: u16, ext: u16, flags: u16| FileRecord {
            frn,
            parent_idx,
            name_offset: offset,
            name_len: len,
            ext_offset: ext,
            volume_id: 0,
            flags,
            size: 0,
            modified_ts: 0,
            created_ts: 0,
        };
    let records = vec![
        record(
            1,
            FileRecord::ROOT_PARENT,
            foo_off,
            foo_len,
            foo_ext,
            crate::model::FLAG_DIRECTORY,
        ),
        record(2, 0, file_off, file_len, file_ext, 0),
    ];
    let cache = DirectoryPathCache::new();
    let root = Arc::from("C:\\");
    let ctx = EvalContext {
        source_id: SourceId(0),
        records: &records,
        arena: &arena,
        path_cache: &cache,
        root: &root,
        drive_letter: Some('C'),
        content_hit: None,
        properties: None,
        hierarchy: None,
        dupes: None,
    };
    let query = crate::syntax::parse_query("path:foo");
    let compiled = super::super::compiled::CompiledExpr::compile(&query);
    let rows_for = |budget: usize| {
        let prepared = PathPrecomputation::prepare_with_budget(
            &compiled.path_terms,
            &ctx,
            &CancellationToken::new(),
            budget,
        );
        let mut match_cache = PathMatchCache::default();
        records
            .iter()
            .enumerate()
            .filter(|(idx, rec)| {
                super::super::evaluate_compiled_expr(
                    rec,
                    *idx as u32,
                    &ctx,
                    &compiled.expr,
                    &prepared,
                    &mut match_cache,
                )
            })
            .map(|(idx, _)| idx as u32)
            .collect::<Vec<_>>()
    };
    let disabled = PathPrecomputation::prepare_with_budget(
        &compiled.path_terms,
        &ctx,
        &CancellationToken::new(),
        0,
    );
    assert!(
        disabled.terms[0].is_none(),
        "zero budget must not precompute term matches"
    );
    let enabled = PathPrecomputation::prepare_with_budget(
        &compiled.path_terms,
        &ctx,
        &CancellationToken::new(),
        MAX_PATH_PRECOMPUTE_BYTES,
    );
    assert!(
        enabled.terms[0].is_some(),
        "a sufficient budget must precompute term matches"
    );
    let fallback = rows_for(0);
    let precomputed = rows_for(MAX_PATH_PRECOMPUTE_BYTES);
    assert_eq!(
        fallback, precomputed,
        "budget fallback must agree with precomputation"
    );
    assert_eq!(fallback, vec![0, 1]);
    let public_rows =
        super::super::execute_query_with_context(&ctx, &query, &CancellationToken::new());
    assert_eq!(fallback, public_rows);
}

#[test]
fn cancellation_token_stops_execute_query_without_rows() {
    let mut arena = NamePool::default();
    let (root_off, root_len, root_ext) = arena.insert("root");
    let (child_off, child_len, child_ext) = arena.insert("child");
    let dir = |frn: u64, parent_idx: u32, offset: u32, len: u16, ext: u16| FileRecord {
        frn,
        parent_idx,
        name_offset: offset,
        name_len: len,
        ext_offset: ext,
        volume_id: 0,
        flags: crate::model::FLAG_DIRECTORY,
        size: 0,
        modified_ts: 0,
        created_ts: 0,
    };
    let mut records = vec![dir(
        1,
        FileRecord::ROOT_PARENT,
        root_off,
        root_len,
        root_ext,
    )];
    for i in 0..128u64 {
        records.push(dir(i + 2, 0, child_off, child_len, child_ext));
    }
    let cache = DirectoryPathCache::new();
    let root = Arc::from("C:\\");
    let ctx = EvalContext {
        source_id: SourceId(0),
        records: &records,
        arena: &arena,
        path_cache: &cache,
        root: &root,
        drive_letter: Some('C'),
        content_hit: None,
        properties: None,
        hierarchy: None,
        dupes: None,
    };
    let query = crate::syntax::parse_query("path:child");
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(
        super::super::execute_query_with_context(&ctx, &query, &cancelled).is_empty(),
        "a cancelled query must return no rows"
    );
    assert_eq!(
        super::super::execute_query_with_context(&ctx, &query, &CancellationToken::new()).len(),
        128,
        "the same query without cancellation returns every child directory"
    );
}
