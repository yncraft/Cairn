// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{OpenFileError, open_file};

#[test]
fn open_file_rejects_invalid_or_missing_paths_before_shell_execute() {
    let invalid = open_file("").expect_err("empty path must be rejected");
    assert!(matches!(invalid, OpenFileError::InvalidPath), "{invalid}");
    let missing =
        open_file("Cairn file that does not exist.txt").expect_err("missing path must be rejected");
    assert!(matches!(missing, OpenFileError::NotFound), "{missing}");
}
