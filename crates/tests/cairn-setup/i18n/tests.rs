// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::I18n;

#[test]
fn every_visible_and_failure_key_resolves_in_both_languages() {
    for lang in ["zh-CN", "en-US"] {
        let i18n = I18n::new(lang);
        for key in [
            "location_title",
            "action_install",
            "uninstall_title",
            "uninstall_files_removed_title",
            "uninstall_record_remaining",
            "action_remove_remaining",
            "error_title",
            "error_uninstall_msi_cancelled",
            "error_uninstall_msi_busy",
            "error_uninstall_msi_platform",
            "error_uninstall_msi_fatal",
            "error_uninstall_msi_invalid",
            "error_uninstall_cleanup_failed",
            "error_uninstall_not_installed",
        ] {
            assert_ne!(i18n.get(key), key, "{lang} is missing {key}");
        }
    }
    assert_eq!(I18n::new("de-DE").get("action_install"), "Install");
}

#[test]
fn placeholders_are_formatted_not_exposed() {
    let en = I18n::new("en-US");
    let text = en
        .format("progress_percent", &[("percent", "42")])
        .replace(['\u{2068}', '\u{2069}'], "");
    assert_eq!(text, "42%");

    let zh = I18n::new("zh-CN");
    let version = crate::product_version();
    let text = zh.format("maintenance_installed", &[("version", version)]);
    assert!(text.contains(version));
    assert!(!text.contains("$version"));
}

#[test]
fn a_failure_page_never_shows_the_raw_installer_code() {
    for lang in ["zh-CN", "en-US"] {
        let i18n = I18n::new(lang);
        let text = i18n.format("error_msi_unknown", &[("code", "1603")]);
        assert!(!text.contains("1603"), "{lang} leaks the installer code");
        assert!(!text.contains("$code"), "{lang} leaks a raw placeholder");
    }
}

#[test]
fn the_uninstall_sentences_do_not_repeat_the_install_sentences() {
    for lang in ["zh-CN", "en-US"] {
        let i18n = I18n::new(lang);
        for (install_key, uninstall_key) in [
            ("error_msi_cancelled", "error_uninstall_msi_cancelled"),
            ("error_msi_busy", "error_uninstall_msi_busy"),
            ("error_msi_platform", "error_uninstall_msi_platform"),
            ("error_msi_fatal", "error_uninstall_msi_fatal"),
            ("error_msi_invalid", "error_uninstall_msi_invalid"),
        ] {
            assert_ne!(
                i18n.get(install_key),
                i18n.get(uninstall_key),
                "{lang} reuses the install wording for {uninstall_key}"
            );
        }
    }
}
