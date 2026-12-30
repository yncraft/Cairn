// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn bulk_reserve_admits_the_requested_entries_without_regrowth() {
    let mut lookup = FrnLookup::new();
    lookup.reserve(10_000);
    let reserved_bytes = lookup.allocated_bytes();
    assert!(reserved_bytes > 0);
    for i in 0..10_000u64 {
        lookup.push(i, i as u32);
    }
    assert_eq!(lookup.len(), 10_000);
    assert_eq!(
        lookup.allocated_bytes(),
        reserved_bytes,
        "a bulk reservation must cover every pushed entry without regrowth"
    );
    for i in [0u64, 4_999, 9_999] {
        assert_eq!(lookup.get(i), Some(&[i as u32][..]));
    }
}

#[test]
fn insertion_and_removal_match_a_standard_hash_map() {
    let mut lookup = FrnLookup::new();
    let mut model: std::collections::HashMap<u64, Vec<u32>> = std::collections::HashMap::new();
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for step in 0..10_000u32 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let frn = state % 4_096;
        if state.is_multiple_of(11) {
            let removed = lookup.remove(frn);
            assert_eq!(
                removed,
                model.remove(&frn).is_some(),
                "remove({frn}) at {step}"
            );
        } else {
            lookup.push(frn, step);
            model.entry(frn).or_default().push(step);
        }
        let expected = model.get(&frn).map(Vec::as_slice);
        assert_eq!(lookup.get(frn), expected, "frn {frn} after step {step}");
    }
    assert_eq!(lookup.len(), model.len());
    assert_eq!(
        lookup.multi_link_count(),
        model.values().filter(|v| v.len() > 1).count()
    );
}

#[test]
fn reserving_zero_keeps_the_table_unallocated() {
    let mut lookup = FrnLookup::new();
    lookup.reserve(0);
    assert_eq!(lookup.allocated_bytes(), 0);
    lookup.push(7, 7);
    assert_eq!(lookup.get(7), Some(&[7][..]));
}

#[test]
fn sequential_pushes_grow_logarithmically_with_headroom() {
    let mut lookup = FrnLookup::new();
    let mut allocated = lookup.allocated_bytes();
    let mut growths = 0;
    for frn in 0..20_000u64 {
        lookup.push(frn, frn as u32);
        let current = lookup.allocated_bytes();
        if current != allocated {
            allocated = current;
            growths += 1;
        }
    }
    assert_eq!(lookup.len(), 20_000);
    assert!(growths <= 40, "growths = {growths}");
    assert!(
        lookup.allocated_bytes() <= lookup.len() * 24,
        "per-entry overhead stayed at {} bytes",
        lookup.allocated_bytes() / lookup.len()
    );
}
