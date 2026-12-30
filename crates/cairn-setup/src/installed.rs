// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Only a successful MSI enumeration can establish that no related product remains.
//! Interrupted installs may leave multiple registrations under one upgrade code.

use std::path::PathBuf;

use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::System::ApplicationInstallationAndServicing::{
    INSTALLPROPERTY_INSTALLLOCATION, INSTALLPROPERTY_VERSIONSTRING, MsiEnumRelatedProductsW,
    MsiGetProductInfoW,
};
use windows_sys::Win32::System::Registry::{
    KEY_WOW64_32KEY, KEY_WOW64_64KEY, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
};

use crate::model::{InstalledProduct, default_install_dir};
use crate::msi::LegacyUninstall;
use crate::registry::{optional_subkey_value, read_hklm_string, subkeys};
use crate::{ARP_REGISTRY_KEY, PRODUCT_REGISTRY_KEY};

const UNINSTALL_KEYS: [&str; 2] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstalledProductState {
    Present(InstalledProduct),
    Absent,
    Unavailable { code: u32 },
}

impl InstalledProductState {
    pub fn require_available(self) -> Result<Option<InstalledProduct>, u32> {
        match self {
            Self::Present(product) => Ok(Some(product)),
            Self::Absent => Ok(None),
            Self::Unavailable { code } => Err(code),
        }
    }
}

#[derive(Default)]
struct RegistrySignals {
    product_version: Option<String>,
    product_install_folder: Option<String>,
    arp_display_version: Option<String>,
    arp_install_location: Option<String>,
    arp_display_name: Option<String>,
}

#[derive(Clone, Copy)]
enum ProductAttribute {
    Version,
    InstallLocation,
}

pub fn installed_product() -> InstalledProductState {
    resolve(
        find_product_codes_checked(),
        registry_signals(),
        product_info,
        default_install_dir,
    )
}

fn registry_signals() -> Result<RegistrySignals, u32> {
    Ok(RegistrySignals {
        product_version: read_hklm_string(
            PRODUCT_REGISTRY_KEY,
            "Version",
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
        )?,
        product_install_folder: read_hklm_string(
            PRODUCT_REGISTRY_KEY,
            "InstallFolder",
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
        )?,
        arp_display_version: read_hklm_string(
            ARP_REGISTRY_KEY,
            "DisplayVersion",
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
        )?,
        arp_install_location: read_hklm_string(
            ARP_REGISTRY_KEY,
            "InstallLocation",
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
        )?,
        arp_display_name: read_hklm_string(
            ARP_REGISTRY_KEY,
            "DisplayName",
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
        )?,
    })
}

fn resolve(
    enumeration: Result<Vec<String>, u32>,
    registry: Result<RegistrySignals, u32>,
    product_info: impl Fn(&str, ProductAttribute) -> Option<String>,
    default_dir: impl FnOnce() -> PathBuf,
) -> InstalledProductState {
    let codes = match enumeration {
        Ok(codes) => codes,
        Err(code) => return InstalledProductState::Unavailable { code },
    };
    let registry = match registry {
        Ok(registry) => registry,
        Err(code) => return InstalledProductState::Unavailable { code },
    };
    if let Some(product_code) = codes.first() {
        let version = product_info(product_code, ProductAttribute::Version)
            .filter(|value| !value.is_empty())
            .or(registry.product_version)
            .unwrap_or_default();
        let install_dir = product_info(product_code, ProductAttribute::InstallLocation)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| registry.product_install_folder.map(PathBuf::from))
            .unwrap_or_else(default_dir);
        return InstalledProductState::Present(InstalledProduct {
            version,
            install_dir,
            product_code: Some(product_code.clone()),
        });
    }

    let arp_named = registry
        .arp_display_name
        .as_ref()
        .is_some_and(|name| name.eq_ignore_ascii_case("Cairn"));
    let arp_present = arp_named
        || registry.arp_display_version.is_some()
        || registry.arp_install_location.is_some();
    if registry.product_version.is_none()
        && registry.product_install_folder.is_none()
        && !arp_present
    {
        return InstalledProductState::Absent;
    }
    InstalledProductState::Present(InstalledProduct {
        version: registry
            .product_version
            .or(registry.arp_display_version)
            .unwrap_or_default(),
        install_dir: registry
            .product_install_folder
            .or(registry.arp_install_location)
            .map_or_else(default_dir, PathBuf::from),
        product_code: None,
    })
}

fn upgrade_code_guid() -> String {
    format!("{{{}}}", crate::MSI_UPGRADE_CODE)
}

fn all_products_are_expected(current: &[String], expected: &[String]) -> bool {
    current.iter().all(|code| expected.contains(code))
}

pub(crate) fn remove_registration_if_unexpected(
    expected: &[String],
    install_dir: &std::path::Path,
) -> Result<Vec<String>, String> {
    let Some(_lock) = crate::platform::acquire_msi_execution(30_000) else {
        return Err("another Windows Installer operation is running".to_string());
    };
    let current = find_product_codes_checked()
        .map_err(|error| format!("MSI product enumeration failed: {error}"))?;
    if !all_products_are_expected(&current, expected) {
        return Err(
            "Cairn was installed while the uninstaller was running; close it and try again."
                .to_string(),
        );
    }
    crate::platform::remove_orphan_registration(install_dir)
}

pub fn find_product_codes_checked() -> Result<Vec<String>, u32> {
    let Some(upgrade) =
        crate::win32_wide::to_wide_os_nul_checked(std::ffi::OsStr::new(&upgrade_code_guid()))
    else {
        return Err(windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER);
    };
    let mut codes = Vec::new();
    let mut index = 0u32;
    loop {
        let mut product = [0u16; 39];
        // SAFETY: `upgrade` is null-terminated and lives for the call; `product` fits a 38-char GUID plus NUL.
        let result =
            unsafe { MsiEnumRelatedProductsW(upgrade.as_ptr(), 0, index, product.as_mut_ptr()) };
        if result == ERROR_NO_MORE_ITEMS {
            return Ok(codes);
        }
        if result != ERROR_SUCCESS {
            return Err(result);
        }
        let code = utf16_until_nul(&product);
        if !code.is_empty() && !codes.contains(&code) {
            codes.push(code);
        }
        index = index.saturating_add(1);
    }
}

pub fn legacy_burn_uninstallers() -> Result<Vec<LegacyUninstall>, u32> {
    let mut found = Vec::new();
    for (base, view) in UNINSTALL_KEYS
        .iter()
        .zip([KEY_WOW64_64KEY, KEY_WOW64_32KEY])
    {
        for subkey in subkeys(base, view)? {
            let path = format!(r"{base}\{subkey}");
            let Some(display) = optional_subkey_value(
                &path,
                "DisplayName",
                read_hklm_string(&path, "DisplayName", RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ),
            ) else {
                continue;
            };
            if !display.eq_ignore_ascii_case("Cairn") {
                continue;
            }
            let quiet = optional_subkey_value(
                &path,
                "QuietUninstallString",
                read_hklm_string(
                    &path,
                    "QuietUninstallString",
                    RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                ),
            );
            let command = match quiet {
                Some(command) => command,
                None => {
                    let Some(command) = optional_subkey_value(
                        &path,
                        "UninstallString",
                        read_hklm_string(
                            &path,
                            "UninstallString",
                            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                        ),
                    ) else {
                        continue;
                    };
                    command
                }
            };
            let mut parts = split_command_line(&command);
            if parts.is_empty() {
                continue;
            }
            let program = PathBuf::from(parts.remove(0));
            let is_legacy_setup = program
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(crate::PRODUCT_SETUP));
            if !is_legacy_setup {
                continue;
            }
            let Some(parent) = program.parent() else {
                continue;
            };
            if crate::model::validate_install_path(&parent.to_string_lossy()).is_err()
                || !program.is_file()
            {
                continue;
            }
            let candidate = LegacyUninstall {
                program,
                args: parts,
            };
            if !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    Ok(found)
}

const MAX_MSI_PROPERTY_CHARS: usize = 65_536;

fn product_info(product_code: &str, attribute: ProductAttribute) -> Option<String> {
    let attribute = match attribute {
        ProductAttribute::Version => INSTALLPROPERTY_VERSIONSTRING,
        ProductAttribute::InstallLocation => INSTALLPROPERTY_INSTALLLOCATION,
    };
    let product = crate::win32_wide::to_wide_os_nul_checked(std::ffi::OsStr::new(product_code))?;
    let mut length = 0u32;
    // SAFETY: `product` and `attribute` are null-terminated; passing `None` buffer queries required length into `length`.
    let status = unsafe {
        MsiGetProductInfoW(
            product.as_ptr(),
            attribute,
            std::ptr::null_mut(),
            &raw mut length,
        )
    };
    if status != ERROR_SUCCESS && status != ERROR_MORE_DATA {
        return None;
    }
    let mut required = length;
    for _ in 0..4 {
        let capacity = (required as usize).checked_add(1)?;
        if capacity > MAX_MSI_PROPERTY_CHARS {
            return None;
        }
        let mut buffer = vec![0u16; capacity];
        let mut length = buffer.len() as u32;
        // SAFETY: `buffer` has capacity `length` UTF-16 code units matching the `length` pointer passed to MsiGetProductInfoW.
        let status = unsafe {
            MsiGetProductInfoW(
                product.as_ptr(),
                attribute,
                buffer.as_mut_ptr(),
                &raw mut length,
            )
        };
        if status == ERROR_SUCCESS {
            let length = (length as usize).min(buffer.len());
            return Some(String::from_utf16_lossy(&buffer[..length]));
        }
        if status != ERROR_MORE_DATA || length <= required {
            return None;
        }
        required = length;
    }
    None
}

fn utf16_until_nul(buffer: &[u16]) -> String {
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

pub fn split_command_line(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for ch in input.chars() {
        match ch {
            '"' => quoted = !quoted,
            ch if ch.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            ch => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

#[cfg(test)]
#[path = "../../tests/cairn-setup/installed/tests.rs"]
mod tests;
