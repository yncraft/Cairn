// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn launch_applies_flags_and_only_the_first_query() {
    let launch = Launch::parse(
        [
            "--autostart",
            "--collapsed",
            "--unknown",
            "file: 测试",
            "--open-match",
            "ignored",
        ]
        .map(String::from),
    );
    assert!(launch.hidden && launch.collapsed && launch.settings);
    assert_eq!(launch.query.as_deref(), Some("file: 测试"));
    let forwarded = Launch::parse(["--sidebar-collapsed".to_owned()]);
    assert!(forwarded.collapsed);
    assert!(!forwarded.hidden && !forwarded.settings && forwarded.query.is_none());
}
