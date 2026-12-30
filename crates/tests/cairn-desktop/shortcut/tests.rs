// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn menu_and_tooltip_keycaps_have_distinct_windows_keys() {
    let labels = [
        "Ctrl", "Shift", "Alt", "Enter", "Del", "F2", "←", "→", "\\", "A", "B", "C", "F", "I", "N",
        "R", "T", "U", "V", "W", "X", "Y", "Z",
    ];
    let mut mapped = std::collections::HashSet::new();
    for label in labels {
        assert!(mapped.insert(virtual_key(label).expect(label)), "{label}");
    }
    assert_eq!(virtual_key("F2"), Some(0x71));
    assert_eq!(virtual_key("N"), Some(0x4e));
    assert_eq!(virtual_key("Ctrl+N"), None);
}
