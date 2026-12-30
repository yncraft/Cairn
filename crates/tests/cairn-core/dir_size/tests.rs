// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::model::FLAG_DIRECTORY;

fn push(
    records: &mut Vec<FileRecord>,
    pool: &mut NamePool,
    name: &str,
    parent_idx: u32,
    flags: u16,
    size: u64,
) -> u32 {
    let (name_offset, name_len, ext_offset) = pool.insert(name);
    records.push(FileRecord {
        frn: records.len() as u64 + 1,
        parent_idx,
        name_offset,
        name_len,
        ext_offset,
        volume_id: 2,
        flags,
        size,
        modified_ts: 0,
        created_ts: 0,
    });
    records.len() as u32 - 1
}

#[test]
fn directory_sizes_aggregate_indexed_descendants() {
    let mut pool = NamePool::default();
    let mut records = Vec::new();
    let root = push(
        &mut records,
        &mut pool,
        "C:\\",
        FileRecord::ROOT_PARENT,
        FLAG_DIRECTORY,
        0,
    );
    let windows = push(&mut records, &mut pool, "Windows", root, FLAG_DIRECTORY, 0);
    push(&mut records, &mut pool, "kernel32.dll", windows, 0, 3000);
    push(&mut records, &mut pool, "pagefile.sys", root, 0, 10_000);
    DirectorySizeIndex::apply_directory_sizes(&mut records, &pool);
    assert_eq!(records[root as usize].size, 13_000);
    assert_eq!(records[windows as usize].size, 3_000);
}

#[test]
fn directory_sizes_saturate_instead_of_overflowing() {
    let mut pool = NamePool::default();
    let mut records = Vec::new();
    let root = push(
        &mut records,
        &mut pool,
        "C:\\",
        FileRecord::ROOT_PARENT,
        FLAG_DIRECTORY,
        0,
    );
    push(&mut records, &mut pool, "large.bin", root, 0, u64::MAX);
    push(&mut records, &mut pool, "also-large.bin", root, 0, 1);
    DirectorySizeIndex::apply_directory_sizes(&mut records, &pool);
    assert_eq!(records[root as usize].size, u64::MAX);
}

#[test]
fn without_an_explicit_root_each_top_level_entry_stays_visible() {
    let mut pool = NamePool::default();
    let mut records = Vec::new();
    let a = push(
        &mut records,
        &mut pool,
        "A",
        FileRecord::ROOT_PARENT,
        FLAG_DIRECTORY,
        0,
    );
    push(&mut records, &mut pool, "a.bin", a, 0, 100);
    push(
        &mut records,
        &mut pool,
        "b.bin",
        FileRecord::ROOT_PARENT,
        0,
        50,
    );
    DirectorySizeIndex::apply_directory_sizes(&mut records, &pool);
    assert_eq!(records[a as usize].size, 100);
    assert_eq!(records[a as usize + 1].size, 100);
    assert_eq!(records[a as usize + 2].size, 50);
}

#[test]
fn tombstones_and_orphan_parent_chains_are_excluded() {
    let mut pool = NamePool::default();
    let mut records = Vec::new();
    let dead = push(
        &mut records,
        &mut pool,
        "Dead",
        FileRecord::ROOT_PARENT,
        FLAG_DIRECTORY,
        0,
    );
    let orphan = push(&mut records, &mut pool, "Orphan", 99, FLAG_DIRECTORY, 0);
    push(&mut records, &mut pool, "a.bin", dead, 0, 100);
    push(&mut records, &mut pool, "b.bin", orphan, 0, 200);
    records[dead as usize].flags |= crate::model::FLAG_TOMBSTONE;
    DirectorySizeIndex::apply_directory_sizes(&mut records, &pool);
    assert_eq!(records[dead as usize].size, 0);
    assert_eq!(records[orphan as usize].size, 0);
}
