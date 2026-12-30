// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn shell_success_is_checked_against_payload_identity_not_display_name() {
    let item = |key: &str| RecycleBinItem {
        name: "sample.txt".into(),
        name_lower: "sample.txt".into(),
        extension_lower: "txt".into(),
        original_dir: String::new(),
        original_dir_lower: String::new(),
        fs_path: key.into(),
        deleted_ts: 0,
        size: 0,
        is_dir: false,
    };
    let requested = [Arc::new(item("first")), Arc::new(item("second"))];
    assert_eq!(
        unprocessed(&[item("first"), item("third")], &requested, false),
        ["sample.txt"]
    );
    assert!(unprocessed(&[item("third")], &requested, false).is_empty());
    assert_eq!(unprocessed(&[item("third")], &[], true), ["sample.txt"]);
}
