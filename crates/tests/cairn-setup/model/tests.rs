// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{
    InstalledProduct, Launch, PathProblem, Screen, compare_versions, initial_screen,
    uninstall_error_key, validate_install_path,
};
use std::cmp::Ordering;

fn v(parts: &[u64]) -> String {
    parts
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

#[test]
fn a_same_version_build_is_only_up_to_date_with_the_same_product_code() {
    let installed = InstalledProduct {
        version: super::product_version().to_string(),
        install_dir: PathBuf::from(r"C:\Program Files\Cairn"),
        product_code: Some("{AAAA}".to_string()),
    };
    assert!(installed.is_same_build(Some("{aaaa}")));
    assert!(!installed.is_same_build(Some("{BBBB}")));
    assert!(!installed.is_same_build(None));

    let older = InstalledProduct {
        version: v(&[0, 0, 9]),
        ..installed.clone()
    };
    assert!(!older.is_same_build(Some("{AAAA}")));
}
use std::path::PathBuf;

fn product(version: &str) -> InstalledProduct {
    InstalledProduct {
        version: version.to_string(),
        install_dir: PathBuf::from(r"C:\Program Files\Cairn"),
        product_code: Some("{00000000-0000-0000-0000-000000000000}".to_string()),
    }
}

#[test]
fn initial_screen_routes_install_upgrade_maintenance_and_uninstall() {
    let mut no_code = product(crate::product_version());
    no_code.product_code = None;
    let current = product(crate::product_version());
    let newer = product(&v(&[99, 0, 0]));
    let older = product(&v(&[0, 0, 1]));
    let burn = product(&v(&[0, 0, 2]));
    let uninstall_target = product(&v(&[0, 0, 1]));

    let cases = [
        (Launch::Setup, None, false, Screen::Location),
        (Launch::Setup, Some(&no_code), false, Screen::Location),
        (Launch::Setup, Some(&newer), false, Screen::Maintenance),
        (Launch::Setup, Some(&current), false, Screen::Maintenance),
        (Launch::Setup, Some(&older), false, Screen::Location),
        (Launch::Setup, Some(&burn), true, Screen::Location),
        (Launch::Uninstall, None, false, Screen::Failed),
        (
            Launch::Uninstall,
            Some(&uninstall_target),
            false,
            Screen::Uninstall,
        ),
    ];
    for (launch, installed, legacy_burn, expected) in cases {
        assert_eq!(
            initial_screen(launch, installed, legacy_burn),
            expected,
            "launch={launch:?} installed={installed:?} legacy_burn={legacy_burn}"
        );
    }
}

#[test]
fn version_order_is_numeric_not_lexical() {
    assert_eq!(
        compare_versions(&v(&[1, 2, 2]), &v(&[1, 2, 10])),
        Ordering::Less
    );
    assert_eq!(
        compare_versions(&v(&[1, 0]), &v(&[1, 0, 0])),
        Ordering::Equal
    );
    assert_eq!(
        compare_versions(&v(&[2, 0, 0]), &v(&[1, 9, 9])),
        Ordering::Greater
    );
}

#[test]
fn invalid_install_paths_are_rejected_with_a_specific_reason() {
    assert_eq!(validate_install_path("  "), Err(PathProblem::Empty));
    assert_eq!(
        validate_install_path(r"Program Files\Cairn"),
        Err(PathProblem::NotAbsolute)
    );
    assert_eq!(
        validate_install_path(r"\\server\share\Cairn"),
        Err(PathProblem::Network)
    );
    assert_eq!(validate_install_path(r"C:\"), Err(PathProblem::Root));
    assert_eq!(
        validate_install_path(r"C:\Windows\Cairn"),
        Err(PathProblem::System)
    );
    assert_eq!(
        validate_install_path(r"C:\Program Files"),
        Err(PathProblem::System)
    );
    assert_eq!(
        validate_install_path(r"C:\Users\Public\Cairn"),
        Err(PathProblem::OutsideProgramFiles)
    );
}

#[test]
fn a_normal_program_files_folder_is_accepted_and_normalized() {
    assert_eq!(
        validate_install_path(r"C:\Program Files\Cairn\"),
        Ok(PathBuf::from(r"C:\Program Files\Cairn"))
    );
    assert_eq!(
        validate_install_path(r"C:\Program Files\Vendor\Cairn"),
        Ok(PathBuf::from(r"C:\Program Files\Vendor\Cairn"))
    );
}

#[test]
fn the_uninstall_flow_names_its_failures_in_uninstall_terms() {
    for (install_key, uninstall_key) in [
        ("error_msi_cancelled", "error_uninstall_msi_cancelled"),
        ("error_msi_busy", "error_uninstall_msi_busy"),
        ("error_msi_platform", "error_uninstall_msi_platform"),
        ("error_msi_fatal", "error_uninstall_msi_fatal"),
        ("error_msi_invalid", "error_uninstall_msi_invalid"),
        ("error_msi_cleanup_failed", "error_uninstall_cleanup_failed"),
        ("error_not_installed", "error_uninstall_not_installed"),
        ("error_staging", "error_uninstall_staging"),
        ("error_msi_unknown", "error_uninstall_msi_unknown"),
    ] {
        assert_eq!(uninstall_error_key(install_key), uninstall_key);
    }
}

#[test]
fn an_install_only_failure_falls_back_to_the_uninstall_sentence() {
    assert_eq!(
        uninstall_error_key("error_legacy_failed"),
        "error_uninstall_msi_unknown"
    );
    assert_eq!(
        uninstall_error_key("error_no_payload"),
        "error_uninstall_msi_unknown"
    );
}
