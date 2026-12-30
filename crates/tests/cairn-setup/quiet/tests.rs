// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{
    EXIT_ERROR, EXIT_OK, EXIT_REBOOT, exit_code, quiet_setup_with_discovery,
    quiet_uninstall_with_discovery,
};
use crate::installed::InstalledProductState;
use crate::msi::{MsiFailure, MsiSuccess};

#[test]
fn quiet_setup_fails_before_payload_extraction_when_discovery_is_unavailable() {
    let code = quiet_setup_with_discovery(
        false,
        None,
        || InstalledProductState::Unavailable { code: 1618 },
        || Ok(Vec::new()),
        |_| panic!("payload extraction must not run after failed discovery"),
    );
    assert_eq!(code, EXIT_ERROR);
}

#[test]
fn quiet_uninstall_does_not_clean_up_when_discovery_is_unavailable() {
    let code = quiet_uninstall_with_discovery(
        || InstalledProductState::Unavailable { code: 1618 },
        || panic!("cleanup must not run after failed discovery"),
    );
    assert_eq!(code, EXIT_ERROR);
}

#[test]
fn cleanup_failures_override_success_and_reboot_required() {
    let success = MsiSuccess {
        restart_required: true,
    };
    assert_eq!(exit_code(None, Some(&success), false), EXIT_REBOOT);
    assert_eq!(exit_code(None, Some(&success), true), EXIT_ERROR);
    assert_eq!(exit_code(None, None, false), EXIT_OK);
    assert_eq!(exit_code(None, None, true), EXIT_ERROR);
}

#[test]
fn msi_failures_remain_errors_when_cleanup_also_fails() {
    let failure = MsiFailure {
        code: 1603,
        kind: crate::msi::FailureKind::Fatal,
        log: std::path::PathBuf::from("uninstall.log"),
    };
    assert_eq!(exit_code(Some(&failure), None, false), EXIT_ERROR);
    assert_eq!(exit_code(Some(&failure), None, true), EXIT_ERROR);
}
