// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

#[test]
fn property_stamps_keep_filetime_ticks_distinct() {
    let first = 133_800_000_000_000_000i64;
    let mut tables = super::PropertySideTables::new(true);
    let source = crate::property_store::SourceId(1);
    let data = super::RecordPropertyData {
        dimensions: Some((100, 200)),
        ..Default::default()
    };
    assert!(tables.upsert(source, 42, &data, first));
    assert!(tables.get(source, 42, first).is_some());
    assert!(
        tables.get(source, 42, first + 10_000).is_none(),
        "a modification one millisecond later must invalidate the slot"
    );
    assert!(
        tables.get(source, 42, first + (1i64 << 32)).is_none(),
        "timestamps 2^32 ticks apart must not collide as plain u32 truncation would"
    );
}

#[test]
fn retaining_present_sources_drops_the_rest() {
    let mut tables = super::PropertySideTables::new(true);
    let data = super::RecordPropertyData {
        dimensions: Some((10, 20)),
        ..Default::default()
    };
    let present = crate::property_store::SourceId(1);
    let removed = crate::property_store::SourceId(2);
    assert!(tables.upsert(present, 7, &data, 12));
    assert!(tables.upsert(removed, 8, &data, 12));

    tables.retain_sources(&std::collections::HashSet::from([present.0]));

    assert!(tables.get(present, 7, 12).is_some());
    assert!(tables.get(removed, 8, 12).is_none());
}

#[test]
fn unchanged_source_retention_does_not_rebuild_or_compact() {
    let mut tables = super::PropertySideTables::new(true);
    let source = crate::property_store::SourceId(2);
    let data = super::RecordPropertyData {
        author: Some("author".to_string()),
        ..Default::default()
    };
    assert!(tables.upsert(source, 1, &data, 10));
    let before = tables.allocated_bytes();

    assert!(!tables.retain_source_keys(source, &std::collections::HashSet::from([1])));
    assert_eq!(tables.allocated_bytes(), before);
    assert_eq!(tables.get(source, 1, 10).unwrap().author, Some("author"));
}

#[test]
fn retaining_keys_preserves_wide_numeric_overflow_values() {
    let mut tables = super::PropertySideTables::new(true);
    let source = crate::property_store::SourceId(2);
    let data = super::RecordPropertyData {
        length_ms: Some(u64::MAX),
        dimensions: Some((u32::MAX, u32::MAX)),
        framerate_mfps: Some(u32::MAX),
        ..Default::default()
    };
    for key in 1..=3 {
        assert!(tables.upsert(source, key, &data, 10));
    }

    tables.retain_source_keys(source, &std::collections::HashSet::from([1, 3]));

    assert_eq!(tables.get(source, 1, 10).unwrap().to_owned(), data);
    assert_eq!(tables.get(source, 3, 10).unwrap().to_owned(), data);
    assert!(tables.get(source, 2, 10).is_none());
    assert_eq!(tables.record_count(), 2);
}

#[test]
fn overflow_storage_shrinks_after_values_become_common() {
    let mut tables = super::PropertySideTables::new(true);
    let source = crate::property_store::SourceId(2);
    let wide = super::RecordPropertyData {
        length_ms: Some(u64::MAX),
        dimensions: Some((u32::MAX, u32::MAX)),
        framerate_mfps: Some(u32::MAX),
        ..Default::default()
    };
    for key in 1..=512 {
        assert!(tables.upsert(source, key, &wide, 10));
    }
    let before = tables.allocated_bytes();
    let common = super::RecordPropertyData {
        length_ms: Some(1),
        dimensions: Some((1, 1)),
        framerate_mfps: Some(1),
        ..Default::default()
    };
    for key in 2..=512 {
        assert!(tables.upsert(source, key, &common, 10));
    }

    assert!(tables.allocated_bytes() < before);
    assert_eq!(tables.get(source, 1, 10).unwrap().to_owned(), wide);
    assert_eq!(tables.get(source, 2, 10).unwrap().to_owned(), common);
}

#[test]
fn cloned_tables_keep_lookup_hints_isolated() {
    let source = crate::property_store::SourceId(2);
    let mut original = super::PropertySideTables::new(true);
    let data = super::RecordPropertyData {
        author: Some("author".to_string()),
        ..Default::default()
    };
    assert!(original.upsert(source, 1, &data, 10));
    assert!(original.upsert(source, 2, &data, 10));
    let mut cloned = original.clone();

    assert!(original.remove(source, 1));
    assert!(cloned.remove(source, 2));
    assert!(cloned.get(source, 1, 10).is_some());
    assert!(original.get(source, 1, 10).is_none());
    assert!(original.get(source, 2, 10).is_some());
    assert!(cloned.get(source, 2, 10).is_none());
}

#[test]
fn retained_table_generation_cannot_collide_with_a_stale_lookup_hint() {
    let source = crate::property_store::SourceId(2);
    let mut tables = super::PropertySideTables::new(true);
    for (key, length_ms) in [(10u64, 111u64), (20, 222), (30, 333)] {
        let data = super::RecordPropertyData {
            length_ms: Some(length_ms),
            ..Default::default()
        };
        assert!(tables.upsert(source, key, &data, 10));
    }
    assert_eq!(tables.get(source, 30, 10).unwrap().length_ms, Some(333));

    let hint_generation = super::PROPERTY_LOOKUP_HINT
        .with(|hint| hint.borrow().map(|hint| hint.generation))
        .expect("get seeds the lookup hint");
    while super::NEXT_PROPERTY_TABLE_GENERATION.load(std::sync::atomic::Ordering::Relaxed)
        < hint_generation
    {
        drop(super::SourcePropertyTable::default());
    }

    tables.retain_source_keys(source, &std::collections::HashSet::from([30]));

    assert_eq!(tables.get(source, 30, 10).unwrap().length_ms, Some(333));
    assert!(tables.get(source, 10, 10).is_none());
    assert!(tables.get(source, 20, 10).is_none());
}

#[test]
fn repeated_full_property_sets_stay_within_the_per_record_budget() {
    let mut tables = super::PropertySideTables::new(true);
    let source = crate::property_store::SourceId(2);
    let data = super::RecordPropertyData {
        length_ms: Some(30_000),
        author: Some("cairn Author Name".to_string()),
        tags: Some("alpha;beta;gamma;delta;echo".to_string()),
        dimensions: Some((3840, 2160)),
        framerate_mfps: Some(29_970),
    };
    assert!(tables.upsert(source, 1, &data, 10));
    tables.compact_strings();
    let baseline = tables.allocated_bytes();

    for record_key in 2..=100_000 {
        assert!(tables.upsert(source, record_key, &data, 10));
    }
    tables.compact_strings();

    let growth = tables.allocated_bytes().saturating_sub(baseline);
    assert!(
        growth <= 34 * 99_999,
        "full property growth {growth} bytes exceeds 34 B/record",
    );
}

#[test]
fn randomized_updates_match_an_owned_reference_model() {
    let mut tables = super::PropertySideTables::new(true);
    let mut expected = std::collections::HashMap::new();
    let mut state = 0x4d59_5df4_d0f3_3173u64;
    for step in 1u32..=20_000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let record_key = (state % 20_000) + 1;
        let source = crate::property_store::SourceId(((state >> 32) % 4) as u32 + 1);
        let data = super::RecordPropertyData {
            length_ms: Some(state),
            author: Some(format!("author-{}", state % 31)),
            tags: Some(format!("tag-{}", state % 17)),
            dimensions: Some(((state >> 8) as u32, (state >> 16) as u32)),
            framerate_mfps: Some((state >> 24) as u32),
        };
        assert!(tables.upsert(source, record_key, &data, step as i64));
        expected.insert((source, record_key), (data, step as i64));

        let removed_key = ((state >> 16) % 20_000) + 1;
        let removed_source = crate::property_store::SourceId(((state >> 32) % 4) as u32 + 1);
        let remove_due = step.is_multiple_of(7);
        let expected_removed =
            remove_due && expected.remove(&(removed_source, removed_key)).is_some();
        let actual_removed = remove_due && tables.remove(removed_source, removed_key);
        assert_eq!(actual_removed, expected_removed);
        if step.is_multiple_of(113) {
            tables.compact_strings();
        }
    }

    for ((source, record_key), (data, modified_ts)) in &expected {
        assert_eq!(
            tables
                .get(*source, *record_key, *modified_ts)
                .unwrap()
                .to_owned(),
            (*data).clone()
        );
    }
    for (source_id, table) in &tables.sources {
        let keys: Vec<u64> = table.entries().map(|entry| entry.key).collect();
        assert_eq!(keys.len(), table.len, "source {source_id:?} length drift");
        assert!(
            keys.windows(2).all(|pair| pair[0] < pair[1]),
            "source {source_id:?} contains duplicate or unsorted keys"
        );
    }
    assert_eq!(tables.record_count(), expected.len());
}

#[test]
fn arena_compaction_runs_before_interning_both_strings_and_skips_empty_slots() {
    let mut tables = super::PropertySideTables::new(true);
    tables.max_string_arena_bytes = 32;
    let source = crate::property_store::SourceId(1);

    let initial = super::RecordPropertyData {
        author: Some("obsolete-author".to_string()),
        ..Default::default()
    };
    assert!(tables.upsert(source, 1, &initial, 10));
    assert!(tables.remove(source, 1));

    let both = super::RecordPropertyData {
        author: Some("alice-author".to_string()),
        tags: Some("rust-tags".to_string()),
        ..Default::default()
    };
    assert!(tables.upsert(source, 2, &both, 20));
    let view = tables.get(source, 2, 20).expect("entry stored");
    assert_eq!(view.author, Some("alice-author"));
    assert_eq!(view.tags, Some("rust-tags"));

    let oversized = super::RecordPropertyData {
        author: Some("exceeds-remaining-arena-budget".to_string()),
        ..Default::default()
    };
    assert!(
        !tables.upsert(source, 2, &oversized, 30),
        "when no property fits, upsert removes the old slot instead of storing presence == 0"
    );
    assert!(tables.get(source, 2, 30).is_none());
    assert_eq!(tables.record_count(), 0);
}
