// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::with_stroke_width;

#[test]
fn a_stroke_width_replaces_every_one() {
    let uri = "data:image/svg+xml,%3Csvg stroke-width='2'%3E%3Cpath stroke-width='2'/%3E%3C/svg%3E";
    assert_eq!(
        with_stroke_width(uri, 1.5).as_deref(),
        Some(
            "data:image/svg+xml,%3Csvg stroke-width='1.5'%3E%3Cpath stroke-width='1.5'/%3E%3C/svg%3E"
        )
    );
    assert_eq!(with_stroke_width(uri, 2.0), None);
    assert_eq!(with_stroke_width(uri, f32::NAN), None);
    assert_eq!(with_stroke_width(uri, 0.0), None);
    assert_eq!(
        with_stroke_width("data:image/svg+xml,%3Csvg fill='currentColor'/%3E", 1.0),
        None
    );
}
