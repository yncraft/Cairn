// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn try_from_raw_parts_rejects_unaligned_arenas() {
    let err = NamePool::try_from_raw_parts(vec![1], Vec::new())
        .expect_err("unequal arena lengths must fail construction");
    assert_eq!(
        err,
        NamePoolPartsError {
            arena_len: 1,
            folded_len: 0,
        }
    );

    let pool = NamePool::try_from_raw_parts(vec![b'a'], vec![b'a'])
        .expect("byte-aligned parts must construct");
    assert_eq!(pool.get_name(0, 1), "a");
    assert_eq!(pool.len(), 1);
}

#[test]
fn serde_deserialization_goes_through_the_alignment_check() {
    let mut pool = NamePool::default();
    let (offset, len, _) = pool.insert("Serde.TXT");
    let encoded = serde_json::to_string(&pool).expect("serialize name pool");
    let decoded: NamePool = serde_json::from_str(&encoded).expect("round-trip name pool");
    assert_eq!(decoded.get_name(offset, len), "Serde.TXT");

    let unaligned = r#"{"arena":[97],"folded_arena":[]}"#;
    let err = serde_json::from_str::<NamePool>(unaligned)
        .expect_err("deserialization must reject unaligned arenas");
    assert!(err.to_string().contains("byte-aligned"), "{err}");
}

#[test]
fn test_name_pool_insert_and_retrieve() {
    let mut pool = NamePool::with_capacity(1024);
    let (off1, len1, ext1) = pool.insert("Hello World.TXT");
    assert_eq!(pool.get_name(off1, len1), "Hello World.TXT");
    assert_eq!(
        std::str::from_utf8(pool.get_folded(off1, len1)).unwrap(),
        "hello world.txt"
    );
    assert_eq!(pool.get_ext(off1, len1, ext1), "TXT");

    let (off2, len2, ext2) = pool.insert("文档.docx");
    assert_eq!(pool.get_name(off2, len2), "文档.docx");
    assert_eq!(pool.get_ext(off2, len2, ext2), "docx");

    let (off3, len3, ext3) = pool.insert("noext");
    assert_eq!(ext3, u16::MAX);
    assert_eq!(pool.get_ext(off3, len3, ext3), "");
}
