// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{is_local_profile, optional_subkey_value, path_without_entry};
use std::path::Path;

#[test]
fn unreadable_unrelated_values_are_skipped() {
    for code in [5, 16387, 234] {
        assert_eq!(
            optional_subkey_value("unrelated", "DisplayName", Err(code)),
            None
        );
    }
    assert_eq!(
        optional_subkey_value("unrelated", "DisplayName", Ok(Some("Cairn".to_string()))),
        Some("Cairn".to_string())
    );
}

#[test]
fn the_machine_path_loses_only_the_install_entry() {
    let install = Path::new(r"C:\Program Files\Cairn");
    assert_eq!(
        path_without_entry(r"C:\Tools;C:\Program Files\Cairn;C:\More", install),
        Some(r"C:\Tools;C:\More".to_string())
    );
    assert_eq!(
        path_without_entry(r#""C:\Program Files\Cairn\";C:\Tools"#, install),
        Some(r"C:\Tools".to_string())
    );
    assert_eq!(
        path_without_entry(r"%SystemRoot%;C:\Program Files\CAIRN", install),
        Some(r"%SystemRoot%".to_string())
    );
    assert_eq!(
        path_without_entry(r"C:\Tools;C:\Program Files\Cairn64", install),
        None
    );
    assert_eq!(path_without_entry(";C:\\Tools", Path::new("")), None);
}

#[test]
fn only_local_profile_paths_are_accepted() {
    assert!(is_local_profile(Path::new(r"C:\Users\Alice")));
    assert!(!is_local_profile(Path::new(
        r"\\server\share\Profiles\Alice"
    )));
    assert!(!is_local_profile(Path::new(r"Profiles\Alice")));
}
