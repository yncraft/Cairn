// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::model::FLAG_DIRECTORY;
use crate::syntax::parse_query;

#[test]
fn self_parent_cycle_and_pre_cancelled_oracle_return_cleanly() {
    let mut arena = NamePool::default();
    let (off, len, ext) = arena.insert("loopdir");
    let records = vec![FileRecord {
        frn: 10,
        parent_idx: 0,
        name_offset: off,
        name_len: len,
        ext_offset: ext,
        volume_id: 0,
        flags: FLAG_DIRECTORY,
        size: 0,
        modified_ts: 100,
        created_ts: 100,
    }];
    let path_cache = DirectoryPathCache::new();
    let root_prefix = crate::path_cache::root_path_for_drive('C');
    let view = SourceView {
        source_id: SourceId::for_drive('C').unwrap(),
        root_prefix: &root_prefix,
        records: &records,
        arena: &arena,
        path_cache: &path_cache,
        generation: 0,
    };
    let props = PropertySideTables::default();
    let policy = QueryPolicy::default();

    let empty_dir = execute_query(
        &view,
        &props,
        &parse_query("empty:"),
        &policy,
        &CancellationToken::new(),
    );
    assert_eq!(empty_dir.rows, vec![0]);

    let cancel = CancellationToken::new();
    cancel.cancel();
    let cancelled = execute_query(
        &view,
        &props,
        &parse_query("dupe: depth:>0"),
        &policy,
        &cancel,
    );
    assert!(cancelled.rows.is_empty());
}

#[test]
fn presorted_date_created_and_extension_match_full_sort() {
    let mut arena = NamePool::default();
    let mut records = Vec::new();
    for i in 0..32u64 {
        let ext = ["txt", "log", "rs", "TXT"][(i % 4) as usize];
        let (name_offset, name_len, ext_offset) = arena.insert(&format!("file{i:02}.{ext}"));
        records.push(FileRecord {
            frn: i + 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 0,
            flags: 0,
            size: i * 10,
            modified_ts: 1000 + i as i64,
            created_ts: 2000 - (i % 8) as i64,
        });
    }
    let path_cache = DirectoryPathCache::new();
    let root_prefix = crate::path_cache::root_path_for_drive('C');
    let view = SourceView {
        source_id: SourceId::for_drive('C').unwrap(),
        root_prefix: &root_prefix,
        records: &records,
        arena: &arena,
        path_cache: &path_cache,
        generation: 0,
    };
    let props = PropertySideTables::default();
    let mut presorted = crate::sort::PresortedIndices::default();
    for col in [SortColumn::DateCreated, SortColumn::Extension] {
        presorted.ensure_column_with_root(col, &records, &arena, &path_cache, &root_prefix);
        let order: &[u32] = match col {
            SortColumn::DateCreated => &presorted.by_date_created,
            SortColumn::Extension => &presorted.by_extension,
            _ => unreachable!(),
        };
        let run = |order: Option<(SortColumn, &[u32])>| {
            execute_query(
                &view,
                &props,
                &parse_query(""),
                &QueryPolicy {
                    sort: SortSpec::single(col, SortDirection::Ascending),
                    presorted_order: order,
                    ..Default::default()
                },
                &CancellationToken::new(),
            )
            .rows
        };
        assert_eq!(run(Some((col, order))), run(None), "{col:?}");
        let other = match col {
            SortColumn::DateCreated => SortColumn::Extension,
            _ => SortColumn::DateCreated,
        };
        assert_eq!(
            run(Some((other, order))),
            run(None),
            "{col:?} mismatched order"
        );
    }
}
