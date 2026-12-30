// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::Locale;
use crate::index::VolumeIssue;

#[test]
fn volume_notices_name_the_drive_and_describe_the_recovery() {
    for language in ["zh-CN", "en-US"] {
        for (issue, name) in [
            (VolumeIssue::Offline, "offline"),
            (VolumeIssue::Snapshot, "snapshot"),
            (VolumeIssue::Rebuilding, "rebuilding"),
        ] {
            let title = Locale::volume_title(language.into(), "D:".into(), issue).unwrap();
            assert!(title.contains("D:"), "{title}");
            let body = Locale::text(language.into(), format!("volume_{name}_body")).unwrap();
            assert!(!body.is_empty());
        }
    }
}

#[test]
fn deletion_names_the_target_and_rename_errors_name_the_invalid_character() {
    for language in ["zh-CN", "en-US"] {
        for permanent in [true, false] {
            let title = |count| {
                Locale::delete_title(language.into(), permanent, "demo.txt".into(), count).unwrap()
            };
            assert_eq!(title(1).contains("demo.txt"), permanent);
            assert!(!title(1).is_empty());
            assert!(title(3).contains('3'));
            assert!(!title(3).contains("demo.txt"));
        }
        assert!(
            super::rename_message(
                language,
                &cairn_desktop::rename::RenameError::InvalidChar('?')
            )
            .contains('?')
        );
    }
}

#[test]
fn selection_and_file_errors_use_the_display_language() {
    let selected = |count| {
        Locale::selected_count("en-US".into(), count)
            .unwrap()
            .replace(['\u{2068}', '\u{2069}'], "")
    };
    assert_eq!(selected(1), "1 item selected");
    assert_eq!(selected(2), "2 items selected");
    for (language, names) in [("zh-CN", "a.txt、b.txt"), ("en-US", "a.txt, b.txt")] {
        let message = super::file_error(
            language,
            super::BinErrorKind::Conflict,
            &["a.txt".into(), "b.txt".into()],
        );
        assert!(message.contains(names), "{message}");
    }
}

#[test]
fn open_failures_use_localized_messages_without_raw_details() {
    use cairn_desktop::os::OpenFileError;
    for language in ["zh-CN", "en-US"] {
        for (error, key) in [
            (OpenFileError::InvalidPath, "file_open_invalid"),
            (OpenFileError::NotFound, "file_open_missing"),
            (OpenFileError::AccessDenied, "file_open_access_denied"),
            (
                OpenFileError::Failed("detail-secret-9f3a".into()),
                "file_open_failed",
            ),
        ] {
            let expected = Locale::text(language.into(), key.into()).unwrap();
            let message = super::open_message(language, &error);
            assert_eq!(message, expected);
            assert!(!message.contains("detail-secret-9f3a"), "{message}");
        }
    }
    assert_ne!(
        super::open_message("zh-CN", &OpenFileError::NotFound),
        super::open_message("en-US", &OpenFileError::NotFound)
    );
}

#[test]
fn missing_text_reports_the_missing_key() {
    assert_eq!(
        Locale::text("zh-CN".into(), "nav_back_unavailable".into()).unwrap(),
        "没有可后退的位置"
    );
    assert_eq!(
        Locale::text("en-US".into(), "definitely_missing_key".into()).unwrap_err(),
        "definitely_missing_key"
    );
}

#[test]
fn limit_notices_format_the_supplied_counts() {
    let selection = Locale::selection_limit("en-US".into(), 1_000).unwrap();
    assert!(selection.contains("1,000"), "{selection}");
    let reveal = Locale::reveal_limit("en-US".into(), 9, 8).unwrap();
    assert!(reveal.contains('9') && reveal.contains('8'), "{reveal}");
}
