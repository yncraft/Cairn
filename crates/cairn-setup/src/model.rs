// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Setup decisions shared by the window and unattended installation.

use std::cmp::Ordering;
use std::path::PathBuf;

pub use crate::install_path::{PathProblem, validate_install_path_under};
use crate::product_version;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Setup,
    Uninstall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Location,
    Installing,
    Finished,
    Failed,
    Maintenance,
    Uninstall,
    Uninstalling,
    Uninstalled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    RemovingOld,
    Preparing,
    Copying,
    Service,
    Finishing,
}

impl Stage {
    pub fn message_key(self) -> &'static str {
        match self {
            Stage::RemovingOld => "progress_removing_old",
            Stage::Preparing => "progress_preparing",
            Stage::Copying => "progress_copying",
            Stage::Service => "progress_service",
            Stage::Finishing => "progress_finishing",
        }
    }

    pub fn from_action(action: &str) -> Option<Self> {
        let action = action.to_ascii_lowercase();
        if action.contains("removeexistingproducts") {
            Some(Stage::RemovingOld)
        } else if action.contains("installfiles") || action.contains("copy") {
            Some(Stage::Copying)
        } else if action.contains("service") || action.contains("startservices") {
            Some(Stage::Service)
        } else if action.contains("registerproduct")
            || action.contains("publishproduct")
            || action.contains("installfinalize")
        {
            Some(Stage::Finishing)
        } else if action.contains("installvalidate")
            || action.contains("installinitialize")
            || action.contains("costinitialize")
        {
            Some(Stage::Preparing)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledProduct {
    pub version: String,
    pub install_dir: PathBuf,
    pub product_code: Option<String>,
}

impl InstalledProduct {
    pub fn is_newer_than_package(&self) -> bool {
        compare_versions(&self.version, product_version()) == Ordering::Greater
    }

    pub fn is_same_as_package(&self) -> bool {
        compare_versions(&self.version, product_version()) == Ordering::Equal
    }

    pub fn is_same_build(&self, package_product_code: Option<&str>) -> bool {
        if !self.is_same_as_package() {
            return false;
        }
        match (self.product_code.as_deref(), package_product_code) {
            (Some(installed), Some(package)) => installed.eq_ignore_ascii_case(package),
            _ => false,
        }
    }
}

pub fn initial_screen(
    launch: Launch,
    installed: Option<&InstalledProduct>,
    legacy_burn: bool,
) -> Screen {
    if launch == Launch::Uninstall {
        return if installed.is_some() {
            Screen::Uninstall
        } else {
            Screen::Failed
        };
    }

    match installed {
        None => Screen::Location,
        Some(_) if legacy_burn => Screen::Location,
        Some(product)
            if product
                .product_code
                .as_deref()
                .is_some_and(|code| !code.trim().is_empty())
                && (product.is_newer_than_package() || product.is_same_as_package()) =>
        {
            Screen::Maintenance
        }
        Some(_) => Screen::Location,
    }
}

pub fn uninstall_error_key(install_key: &str) -> &'static str {
    match install_key {
        "error_msi_cancelled" => "error_uninstall_msi_cancelled",
        "error_msi_busy" => "error_uninstall_msi_busy",
        "error_msi_platform" => "error_uninstall_msi_platform",
        "error_msi_fatal" => "error_uninstall_msi_fatal",
        "error_msi_invalid" => "error_uninstall_msi_invalid",
        "error_msi_cleanup_failed" => "error_uninstall_cleanup_failed",
        "error_not_installed" => "error_uninstall_not_installed",
        "error_staging" => "error_uninstall_staging",
        _ => "error_uninstall_msi_unknown",
    }
}

pub fn validate_install_path(raw: &str) -> Result<PathBuf, PathProblem> {
    validate_install_path_under(raw, &known_program_files())
}

fn known_program_files() -> PathBuf {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::FOLDERID_ProgramFiles;

        if let Ok(path) = crate::platform::known_folder(&FOLDERID_ProgramFiles) {
            return path;
        }
    }
    PathBuf::from(r"C:\Program Files")
}

pub fn default_install_dir() -> PathBuf {
    known_program_files().join("Cairn")
}

fn compare_versions(left: &str, right: &str) -> Ordering {
    let left = version_parts(left);
    let right = version_parts(right);
    let len = left.len().max(right.len());
    for ix in 0..len {
        let a = left.get(ix).copied().unwrap_or(0);
        let b = right.get(ix).copied().unwrap_or(0);
        match a.cmp(&b) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

fn version_parts(version: &str) -> Vec<u64> {
    version
        .split(['.', '-', '+'])
        .map(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/cairn-setup/model/tests.rs"]
mod tests;
