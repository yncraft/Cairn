// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

const ZH: &str = "hello = 你好\nname = 你好，{ $name }";
const EN: &str = "hello = Hello\nname = Hello, { $name }";

#[test]
fn the_bundle_follows_the_language_prefix_and_reports_missing_keys() {
    let messages = Messages::new(ZH, EN);
    assert_eq!(messages.value("zh-CN", "hello").as_deref(), Some("你好"));
    assert_eq!(messages.value("en-US", "hello").as_deref(), Some("Hello"));
    assert_eq!(
        messages.value("de-DE", "hello").as_deref(),
        Some("Hello"),
        "an unsupported language falls back to the English bundle"
    );
    assert!(messages.value("en-US", "absent").is_none());

    let mut args = FluentArgs::new();
    args.set("name", "Cairn");
    let formatted = messages
        .format("en-US", "name", Some(&args))
        .expect("formatted message");
    assert_eq!(
        formatted.replace(['\u{2068}', '\u{2069}'], ""),
        "Hello, Cairn"
    );
}
