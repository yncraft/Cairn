// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{to_wide_nul_checked, to_wide_path_nul_checked};
use std::path::Path;

#[test]
fn checked_wide_conversion_rejects_embedded_nul() {
    assert_eq!(to_wide_nul_checked("ab"), Some(vec![u16::from(b'a'), u16::from(b'b'), 0]));
    assert_eq!(to_wide_nul_checked("a\0b"), None);
    assert_eq!(to_wide_path_nul_checked(Path::new("ab")), Some(vec![u16::from(b'a'), u16::from(b'b'), 0]));
    assert_eq!(to_wide_path_nul_checked(Path::new("a\0b")), None);
}
