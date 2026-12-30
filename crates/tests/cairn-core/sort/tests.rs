// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn every_sort_column_round_trips_through_its_key() {
    for column in [
        SortColumn::Name,
        SortColumn::Path,
        SortColumn::Size,
        SortColumn::DateModified,
        SortColumn::DateCreated,
        SortColumn::Extension,
        SortColumn::Length,
        SortColumn::Author,
        SortColumn::Tags,
        SortColumn::Dimensions,
        SortColumn::Framerate,
    ] {
        assert_eq!(column.key().parse::<SortColumn>(), Ok(column));
    }
    assert_eq!("Name".parse::<SortColumn>(), Ok(SortColumn::Name));
    assert_eq!(
        "DATEMODIFIED".parse::<SortColumn>(),
        Ok(SortColumn::DateModified)
    );
    assert_eq!("extension".parse::<SortColumn>(), Ok(SortColumn::Extension));
    assert_eq!("duration".parse::<SortColumn>(), Ok(SortColumn::Length));
    assert_eq!("fps".parse::<SortColumn>(), Ok(SortColumn::Framerate));
}

#[test]
fn an_unknown_sort_key_is_refused() {
    let error = "bogus".parse::<SortColumn>().expect_err("unknown key");
    assert!(error.to_string().contains("bogus"));
}

#[test]
fn test_natural_sort_numeric() {
    assert_eq!(natural_cmp("file2.txt", "file10.txt"), Ordering::Less);
    assert_eq!(natural_cmp("file10.txt", "file2.txt"), Ordering::Greater);
    assert_eq!(natural_cmp("item1", "item1"), Ordering::Equal);
    assert_eq!(natural_cmp("文档2.docx", "文档10.docx"), Ordering::Less);
    assert_eq!(natural_cmp("a01.txt", "a1.txt"), Ordering::Greater);
}

#[test]
fn test_secondary_sort_key_and_tertiary_stability() {
    let mut arena = NamePool::default();
    let (n0, l0, e0) = arena.insert("b.txt");
    let (n1, l1, e1) = arena.insert("a.txt");
    let (n2, l2, e2) = arena.insert("a.txt");

    let records = vec![
        FileRecord {
            frn: 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: n0,
            name_len: l0,
            ext_offset: e0,
            volume_id: 0,
            flags: 0,
            size: 100,
            modified_ts: 50,
            created_ts: 10,
        },
        FileRecord {
            frn: 2,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: n1,
            name_len: l1,
            ext_offset: e1,
            volume_id: 0,
            flags: 0,
            size: 100,
            modified_ts: 50,
            created_ts: 20,
        },
        FileRecord {
            frn: 3,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: n2,
            name_len: l2,
            ext_offset: e2,
            volume_id: 0,
            flags: 0,
            size: 100,
            modified_ts: 50,
            created_ts: 30,
        },
    ];

    let path_cache = DirectoryPathCache::new();
    let root = root_path_for_drive('C');
    let ctx = SortContext::for_root(&records, &arena, &path_cache, &root);
    let cancel = CancellationToken::new();

    let mut indices = vec![0, 1, 2];
    sort_indices_with_spec(
        &mut indices,
        &ctx,
        &SortSpec::single(SortColumn::Size, SortDirection::Ascending),
        &cancel,
    );
    assert_eq!(indices, vec![1, 2, 0]);

    indices = vec![0, 2, 1];
    sort_indices_with_spec(
        &mut indices,
        &ctx,
        &SortSpec::single(SortColumn::DateModified, SortDirection::Ascending),
        &cancel,
    );
    assert_eq!(indices, vec![1, 2, 0]);

    let mut presorted = PresortedIndices::default();
    let root = root_path_for_drive('C');
    presorted.ensure_column_with_root(SortColumn::Size, &records, &arena, &path_cache, &root);
    assert_eq!(presorted.by_size, vec![1, 2, 0]);
}

#[test]
fn property_sort_precomputes_keys_and_keeps_missing_values_last() {
    use crate::property_store::RecordPropertyData;

    let mut arena = NamePool::default();
    let mut records = Vec::new();
    for (frn, name) in [(1, "b.txt"), (2, "a.txt"), (3, "c.txt"), (4, "a.txt")] {
        let (name_offset, name_len, ext_offset) = arena.insert(name);
        records.push(FileRecord {
            frn,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 0,
            flags: 0,
            size: 0,
            modified_ts: 10,
            created_ts: 10,
        });
    }
    let mut properties = PropertySideTables::new(true);
    let source = SourceId::for_drive('C').unwrap();
    for (record, author) in [(1, "z"), (2, "a"), (4, "a")] {
        properties.upsert(
            source,
            record,
            &RecordPropertyData {
                author: Some(author.to_string()),
                ..Default::default()
            },
            10,
        );
    }
    let path_cache = DirectoryPathCache::new();
    let root = root_path_for_drive('C');
    let mut ctx = SortContext::for_root(&records, &arena, &path_cache, &root);
    ctx.source_id = source;
    ctx.properties = Some(&properties);
    let cancel = CancellationToken::new();

    let mut indices = vec![0, 1, 2, 3];
    sort_indices_with_spec(
        &mut indices,
        &ctx,
        &SortSpec::single(SortColumn::Author, SortDirection::Ascending),
        &cancel,
    );
    assert_eq!(indices, vec![1, 3, 0, 2]);

    indices = vec![3, 2, 1, 0];
    assert!(!cancel.is_cancelled());
    sort_indices_with_spec(
        &mut indices,
        &ctx,
        &SortSpec::single(SortColumn::Author, SortDirection::Descending),
        &cancel,
    );
    assert_eq!(indices, vec![0, 1, 3, 2]);
}

#[test]
fn cmp_ascii_ignore_case_matches_lowercase_ordering() {
    assert_eq!(cmp_ascii_ignore_case("TXT", "txt"), Ordering::Equal);
    assert_eq!(cmp_ascii_ignore_case("doc", "DOCX"), Ordering::Less);
    assert_eq!(cmp_ascii_ignore_case("ZIP", "tar"), Ordering::Greater);
    assert_eq!(cmp_ascii_ignore_case("", "a"), Ordering::Less);
    assert_eq!(cmp_ascii_ignore_case("", ""), Ordering::Equal);
    assert_eq!(cmp_ascii_ignore_case("7Z", "7z"), Ordering::Equal);
    assert_eq!(cmp_ascii_ignore_case("c++", "C++"), Ordering::Equal);
    assert_eq!(cmp_ascii_ignore_case("7z", "zip"), Ordering::Less);
    assert_eq!(cmp_ascii_ignore_case("file", "FILE"), Ordering::Equal);
}

#[test]
fn presorted_clear_releases_backing_buffers() {
    let mut arena = NamePool::default();
    let mut records = Vec::new();
    for i in 0..2_000u64 {
        let (name_offset, name_len, ext_offset) = arena.insert(&format!("item_{i:04}.txt"));
        records.push(FileRecord {
            frn: i + 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 0,
            flags: 0,
            size: i,
            modified_ts: i as i64,
            created_ts: i as i64,
        });
    }
    let cache = DirectoryPathCache::new();
    let mut presorted = PresortedIndices::default();
    let root = root_path_for_drive('C');
    presorted.ensure_column_with_root(SortColumn::Name, &records, &arena, &cache, &root);
    assert!(presorted.allocated_bytes() >= 2_000 * size_of::<u32>());

    presorted.clear();
    assert_eq!(
        presorted.allocated_bytes(),
        0,
        "PresortedIndices::clear must drop backing allocations instead of keeping empty Vec shells"
    );
}

#[test]
fn presorted_date_created_and_extension_match_full_sort_and_merge() {
    let mut arena = NamePool::default();
    let mut records = Vec::new();
    for (name, created_ts) in [
        ("b.TXT", 30),
        ("a.txt", 10),
        ("c.log", 10),
        ("d", 20),
        ("e.TXT", 10),
        ("f.rs", 40),
    ] {
        let (name_offset, name_len, ext_offset) = arena.insert(name);
        records.push(FileRecord {
            frn: records.len() as u64 + 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 0,
            flags: 0,
            size: 0,
            modified_ts: 0,
            created_ts,
        });
    }
    let path_cache = DirectoryPathCache::new();
    let root = root_path_for_drive('C');
    let cancel = CancellationToken::new();
    let full_sort = |ctx: &SortContext<'_>, col: SortColumn| {
        let mut indices: Vec<u32> = (0..records.len() as u32).collect();
        sort_indices_with_spec(
            &mut indices,
            ctx,
            &SortSpec::single(col, SortDirection::Ascending),
            &cancel,
        );
        indices
    };

    let ctx = SortContext::for_root(&records, &arena, &path_cache, &root);
    let mut presorted = PresortedIndices::default();
    for col in [SortColumn::DateCreated, SortColumn::Extension] {
        presorted.ensure_column_with_root(col, &records, &arena, &path_cache, &root);
    }
    assert_eq!(
        presorted.by_date_created,
        full_sort(&ctx, SortColumn::DateCreated)
    );
    assert_eq!(
        presorted.by_extension,
        full_sort(&ctx, SortColumn::Extension)
    );
    assert_eq!(presorted.by_extension[0], 3);
    assert_eq!(presorted.by_date_created[0], 1);

    records[5].created_ts = 5;
    let ctx = SortContext::for_root(&records, &arena, &path_cache, &root);
    let mut changed = vec![5];
    presorted.merge_changed(SortColumn::DateCreated, &mut changed, |i| i == 5, &ctx);
    let mut indices: Vec<u32> = (0..records.len() as u32).collect();
    sort_indices_with_spec(
        &mut indices,
        &ctx,
        &SortSpec::single(SortColumn::DateCreated, SortDirection::Ascending),
        &cancel,
    );
    assert_eq!(presorted.by_date_created, indices);

    let (name_offset, name_len, ext_offset) = arena.insert("f.md");
    records[5].name_offset = name_offset;
    records[5].name_len = name_len;
    records[5].ext_offset = ext_offset;
    let ctx = SortContext::for_root(&records, &arena, &path_cache, &root);
    let mut changed = vec![5];
    presorted.merge_changed(SortColumn::Extension, &mut changed, |i| i == 5, &ctx);
    let mut indices: Vec<u32> = (0..records.len() as u32).collect();
    sort_indices_with_spec(
        &mut indices,
        &ctx,
        &SortSpec::single(SortColumn::Extension, SortDirection::Ascending),
        &cancel,
    );
    assert_eq!(presorted.by_extension, indices);
}

#[test]
fn presorted_packed_date_created_and_extension_match_full_sort() {
    let mut arena = NamePool::default();
    let mut records = Vec::with_capacity(2_048);
    for i in 0..2_048u64 {
        let ext = ["txt", "log", "rs", "md"][(i % 4) as usize];
        let (name_offset, name_len, ext_offset) = arena.insert(&format!("item_{i:04}.{ext}"));
        records.push(FileRecord {
            frn: i + 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 0,
            flags: 0,
            size: 0,
            modified_ts: 0,
            created_ts: ((i * 7919) % 500) as i64,
        });
    }
    assert!(
        records.len() > PACKED_SORT_THRESHOLD,
        "fixture must cross the packed-sort threshold"
    );

    let path_cache = DirectoryPathCache::new();
    let root = root_path_for_drive('C');
    let cancel = CancellationToken::new();
    let ctx = SortContext::for_root(&records, &arena, &path_cache, &root);
    let full_sort = |col: SortColumn| {
        let mut indices: Vec<u32> = (0..records.len() as u32).collect();
        sort_indices_with_spec(
            &mut indices,
            &ctx,
            &SortSpec::single(col, SortDirection::Ascending),
            &cancel,
        );
        indices
    };

    let mut presorted = PresortedIndices::default();
    for col in [SortColumn::DateCreated, SortColumn::Extension] {
        presorted.ensure_column_with_root(col, &records, &arena, &path_cache, &root);
    }
    assert_eq!(presorted.by_date_created.len(), 2_048);
    assert_eq!(presorted.by_extension.len(), 2_048);
    assert_ne!(presorted.by_date_created, presorted.by_extension);
    assert_eq!(
        presorted.by_date_created,
        full_sort(SortColumn::DateCreated)
    );
    assert_eq!(presorted.by_extension, full_sort(SortColumn::Extension));
}

#[test]
fn sort_indices_large_slice_matches_reference_order() {
    let samples = [
        "alpha.txt",
        "Alpha.TXT",
        "alpha1.txt",
        "alpha2.txt",
        "alpha10.txt",
        "alpha01.txt",
        "beta_core.rs",
        "Beta_Core2.rs",
        "beta_core10.rs",
        "00start.log",
        "1start.log",
        "10start.log",
        "文档2.docx",
        "文档10.docx",
        "a",
        "a0",
        "a1",
        "a\x01",
        "",
    ];
    let mut arena = NamePool::default();
    let mut records = Vec::with_capacity(1_600);
    for i in 0..1_600usize {
        let base = samples[i % samples.len()];
        let name = if base.is_empty() {
            String::new()
        } else {
            format!("{base}_{}", i / samples.len())
        };
        let (name_offset, name_len, ext_offset) = arena.insert(&name);
        records.push(FileRecord {
            frn: i as u64 + 1,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset,
            name_len,
            ext_offset,
            volume_id: 0,
            flags: 0,
            size: ((i * 7919) % 500) as u64,
            modified_ts: ((i * 101) % 300) as i64,
            created_ts: ((i * 37) % 200) as i64,
        });
    }
    let cache = DirectoryPathCache::new();
    let cancel = CancellationToken::new();

    let root = root_path_for_drive('C');
    let ctx = SortContext::for_root(&records, &arena, &cache, &root);
    for col in [
        SortColumn::Name,
        SortColumn::Size,
        SortColumn::DateModified,
        SortColumn::DateCreated,
        SortColumn::Extension,
        SortColumn::Path,
    ] {
        for dir in [SortDirection::Ascending, SortDirection::Descending] {
            let mut got: Vec<u32> = (0..records.len() as u32).collect();
            sort_indices_with_spec(&mut got, &ctx, &SortSpec::single(col, dir), &cancel);

            let mut expected: Vec<u32> = (0..records.len() as u32).collect();
            expected.sort_by(|&a, &b| {
                let ra = &records[a as usize];
                let rb = &records[b as usize];
                let na = arena.get_name(ra.name_offset, ra.name_len);
                let nb = arena.get_name(rb.name_offset, rb.name_len);
                let ord = match col {
                    SortColumn::Name => apply_sort_dir(natural_cmp(na, nb), dir),
                    SortColumn::Size => {
                        apply_sort_dir(ra.size.cmp(&rb.size), dir).then_with(|| natural_cmp(na, nb))
                    }
                    SortColumn::DateModified => {
                        apply_sort_dir(ra.modified_ts.cmp(&rb.modified_ts), dir)
                            .then_with(|| natural_cmp(na, nb))
                    }
                    SortColumn::DateCreated => {
                        apply_sort_dir(ra.created_ts.cmp(&rb.created_ts), dir)
                            .then_with(|| natural_cmp(na, nb))
                    }
                    SortColumn::Extension => apply_sort_dir(
                        cmp_ascii_ignore_case(
                            arena.get_ext(ra.name_offset, ra.name_len, ra.ext_offset),
                            arena.get_ext(rb.name_offset, rb.name_len, rb.ext_offset),
                        ),
                        dir,
                    )
                    .then_with(|| natural_cmp(na, nb)),
                    SortColumn::Path => {
                        let root = root_path_for_drive('C');
                        apply_sort_dir(
                            cache
                                .get_parent_path_with_root(&records, &arena, &root, a)
                                .cmp(&cache.get_parent_path_with_root(&records, &arena, &root, b)),
                            dir,
                        )
                        .then_with(|| natural_cmp(na, nb))
                    }
                    _ => unreachable!("loop covers non-property columns"),
                };
                ord.then_with(|| a.cmp(&b))
            });
            assert_eq!(got, expected, "mismatch for col={col:?} dir={dir:?}");
        }
    }
}
