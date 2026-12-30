// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn toggling_the_content_index_keeps_every_other_field() {
    let live = r#"admin_only_query = false
content_index_enabled = false
property_index_enabled = true
content_index_max_bytes = 10485760
excluded_drives = ['F']
excluded_paths = ["$Recycle.Bin", "System Volume Information"]
"#;

    let updated = edit_content(live, true).unwrap();
    let flags: IndexSettings = toml::from_str(&updated).unwrap();
    assert!(flags.content_index_enabled && flags.property_index_enabled);
    let document = updated.parse::<toml::Table>().unwrap();

    assert_eq!(document["content_index_enabled"].as_bool(), Some(true));
    assert_eq!(
        document["excluded_paths"].as_array().unwrap().len(),
        2,
        "exclusion rules must survive the round trip: {updated}"
    );
    assert_eq!(document["excluded_drives"].as_array().unwrap().len(), 1);
    assert_eq!(
        document["content_index_max_bytes"].as_integer(),
        Some(10485760)
    );
    assert_eq!(document["admin_only_query"].as_bool(), Some(false));

    let set_false = edit_content(&updated, false).unwrap();
    assert_eq!(
        set_false.parse::<toml::Table>().unwrap()["content_index_enabled"].as_bool(),
        Some(false),
        "the switch can turn the setting back off explicitly"
    );
    let set_false_again = edit_content(&set_false, false).unwrap();
    assert_eq!(
        set_false_again.parse::<toml::Table>().unwrap()["content_index_enabled"].as_bool(),
        Some(false),
        "a retry is idempotent: it writes the requested state, not a flip"
    );
}

#[test]
fn an_unparsable_live_configuration_is_refused() {
    let error = edit_content("not = = valid toml", true)
        .expect_err("unparsable input must not produce a document");
    assert!(matches!(error, SettingsError::Read(_)));
    assert!(!error.to_string().is_empty());
}
