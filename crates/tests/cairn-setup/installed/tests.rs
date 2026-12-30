// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{InstalledProductState, ProductAttribute, RegistrySignals, resolve};
use std::path::PathBuf;

fn resolve_fixture(
    enumeration: Result<Vec<String>, u32>,
    registry: RegistrySignals,
) -> InstalledProductState {
    resolve(
        enumeration,
        Ok(registry),
        |_code, _attribute| None,
        || PathBuf::from(r"C:\Program Files\Cairn"),
    )
}

#[test]
fn an_enumeration_failure_with_an_empty_registry_is_unavailable_not_absent() {
    let state = resolve_fixture(Err(1618), RegistrySignals::default());
    assert_eq!(state, InstalledProductState::Unavailable { code: 1618 });
    assert_eq!(state.require_available(), Err(1618));
}

#[test]
fn a_successful_empty_enumeration_with_an_empty_registry_is_absent() {
    let state = resolve_fixture(Ok(Vec::new()), RegistrySignals::default());
    assert_eq!(state, InstalledProductState::Absent);
}

#[test]
fn a_registry_read_failure_with_an_empty_enumeration_is_unavailable_not_absent() {
    let state = resolve(
        Ok(Vec::new()),
        Err(5),
        |_code, _attribute| None,
        || PathBuf::from(r"C:\Program Files\Cairn"),
    );
    assert_eq!(state, InstalledProductState::Unavailable { code: 5 });
    assert_eq!(state.require_available(), Err(5));
}

#[test]
fn a_registry_read_failure_stays_unavailable_even_when_msi_finds_a_product() {
    let state = resolve(
        Ok(vec!["{PRODUCT}".to_string()]),
        Err(5),
        |_code, _attribute| None,
        || PathBuf::from(r"C:\Program Files\Cairn"),
    );
    assert_eq!(state, InstalledProductState::Unavailable { code: 5 });
}

#[test]
fn an_enumerated_product_carries_its_msi_fields_and_code() {
    let state = resolve(
        Ok(vec!["{PRODUCT}".to_string()]),
        Ok(RegistrySignals::default()),
        |_code, attribute| match attribute {
            ProductAttribute::Version => Some("4.5.6".to_string()),
            ProductAttribute::InstallLocation => Some(r"D:\Apps\Cairn".to_string()),
        },
        || PathBuf::from(r"C:\Program Files\Cairn"),
    );
    let product = state
        .require_available()
        .expect("available")
        .expect("present");
    assert_eq!(product.version, "4.5.6");
    assert_eq!(product.install_dir, PathBuf::from(r"D:\Apps\Cairn"));
    assert_eq!(product.product_code.as_deref(), Some("{PRODUCT}"));
}

#[test]
fn an_empty_enumeration_falls_back_to_the_registry_evidence() {
    let named_only = RegistrySignals {
        arp_display_name: Some("Cairn".to_string()),
        ..RegistrySignals::default()
    };
    let state = resolve_fixture(Ok(Vec::new()), named_only);
    let product = state
        .require_available()
        .expect("available")
        .expect("the visible entry still counts");
    assert_eq!(product.product_code, None);
    assert_eq!(
        product.install_dir,
        PathBuf::from(r"C:\Program Files\Cairn")
    );

    let versioned = RegistrySignals {
        product_version: Some("4.5.6".to_string()),
        arp_install_location: Some(r"C:\Custom\Cairn".to_string()),
        ..RegistrySignals::default()
    };
    let state = resolve_fixture(Ok(Vec::new()), versioned);
    let product = state
        .require_available()
        .expect("available")
        .expect("registry version");
    assert_eq!(product.version, "4.5.6");
    assert_eq!(product.install_dir, PathBuf::from(r"C:\Custom\Cairn"));
}

#[test]
fn a_versioned_arp_entry_without_a_display_name_still_counts_as_present() {
    let versioned = RegistrySignals {
        arp_display_version: Some("4.5.6".to_string()),
        ..RegistrySignals::default()
    };
    let state = resolve_fixture(Ok(Vec::new()), versioned);
    let product = state
        .require_available()
        .expect("available")
        .expect("an ARP version still marks a product");
    assert_eq!(product.version, "4.5.6");

    let located = RegistrySignals {
        arp_install_location: Some(r"C:\Custom\Cairn".to_string()),
        ..RegistrySignals::default()
    };
    let state = resolve_fixture(Ok(Vec::new()), located);
    assert!(state.require_available().expect("available").is_some());
}

use super::all_products_are_expected;

#[test]
fn a_cleanup_only_owns_products_that_were_registered_when_it_started() {
    let expected = vec!["{A}".to_string()];
    assert!(
        all_products_are_expected(&[], &expected),
        "a record that disappeared on its own is still a useful cleanup"
    );
    assert!(all_products_are_expected(&["{A}".to_string()], &expected));
    assert!(
        !all_products_are_expected(&["{A}".to_string(), "{B}".to_string()], &expected),
        "a product registered after the window opened must survive"
    );
    assert!(
        !all_products_are_expected(&["{B}".to_string()], &[]),
        "a record found by a cleanup launched for no product is not ours to delete"
    );
}

use super::split_command_line;

#[test]
fn an_old_burn_uninstall_command_keeps_a_quoted_program_path() {
    let parts = split_command_line(r#""C:\Program Files\Cairn\CairnSetup.exe" /uninstall /quiet"#);
    assert_eq!(parts[0], r"C:\Program Files\Cairn\CairnSetup.exe");
    assert_eq!(&parts[1..], ["/uninstall", "/quiet"]);
}

#[test]
fn an_unquoted_program_path_is_split_at_whitespace() {
    let parts = split_command_line(r"C:\Cairn\CairnSetup.exe /uninstall");
    assert_eq!(parts, [r"C:\Cairn\CairnSetup.exe", "/uninstall"]);
}
