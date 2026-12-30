// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn recycle_identity_matches_short_and_long_unicode_paths() {
    let root = tempfile::tempdir().unwrap();
    let mut dir = root.path().to_path_buf();
    let short = root.path().join("报告.txt");
    std::fs::write(&short, b"recycle-check").unwrap();
    let id = recycle_identity(short.to_str().unwrap()).unwrap();
    for segment in 0..12 {
        dir.push(format!("资料归档_{segment}_0123456789abcdef"));
    }
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("报告.txt");
    let path = file.to_str().unwrap();
    assert!(path.encode_utf16().count() >= 260);
    std::fs::rename(&short, &file).unwrap();
    assert_eq!(recycle_identity(path).unwrap(), id);
    assert_ne!(id.file_id, 0);
    assert_ne!(id.created, 0);
}
