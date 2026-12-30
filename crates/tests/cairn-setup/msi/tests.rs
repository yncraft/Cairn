// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{FailureKind, MsiFailure, ProgressState, finish};
use std::path::PathBuf;

#[test]
fn progress_records_track_total_and_ticks() {
    let mut state = ProgressState::default();
    assert_eq!(state.apply(0, 100), Some((0, 100)));
    assert_eq!(state.apply(2, 25), Some((25, 100)));
    assert_eq!(state.apply(3, 50), Some((25, 150)));
    assert_eq!(state.apply(2, 200), Some((150, 150)));
    assert_eq!(state.apply(1, 1), None);
}

#[test]
fn orphan_cleanup_creates_the_log_even_without_warnings() {
    let log = unique_log("orphan-success");
    let session = super::start_cleanup(|| Ok(Vec::new()), log.clone());
    assert!(matches!(
        session.events.recv().ok(),
        Some(super::MsiEvent::Done(Ok(_)))
    ));
    let text = std::fs::read_to_string(&log).expect("read cleanup log");
    assert!(text.contains("uninstall cleanup"));
    let _ = std::fs::remove_file(log);
}

#[test]
fn orphan_cleanup_reports_warnings_before_success() {
    let log = unique_log("orphan-warning");
    let session = super::start_cleanup(|| Ok(vec!["locked data".to_string()]), log.clone());
    assert!(matches!(
        session.events.recv().ok(),
        Some(super::MsiEvent::CleanupFailed)
    ));
    assert!(matches!(
        session.events.recv().ok(),
        Some(super::MsiEvent::Done(Ok(_)))
    ));
    let text = std::fs::read_to_string(&log).expect("read cleanup log");
    assert!(text.contains("locked data"));
    let _ = std::fs::remove_file(log);
}

#[test]
fn orphan_cleanup_treats_an_arp_failure_as_an_uninstall_failure() {
    let log = unique_log("orphan-critical");
    let session = super::start_cleanup(
        || Err("Apps & features entry: access denied".to_string()),
        log.clone(),
    );
    assert!(matches!(
        session.events.recv().ok(),
        Some(super::MsiEvent::Done(Err(_)))
    ));
    let text = std::fs::read_to_string(&log).expect("read cleanup log");
    assert!(text.contains("access denied"));
    let _ = std::fs::remove_file(log);
}

fn unique_log(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "CairnSetup-{name}-{}-{}.log",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    ))
}

#[test]
fn installer_exit_codes_map_to_user_facing_outcomes_and_preserve_log_path() {
    let reboot = finish(1641, &PathBuf::from("uninstall.log")).expect("reboot initiated");
    assert!(reboot.restart_required);

    assert_eq!(FailureKind::from_code(1602), FailureKind::Cancelled);
    assert_eq!(FailureKind::from_code(1618), FailureKind::Busy);
    assert_eq!(FailureKind::from_code(1620), FailureKind::InvalidPackage);
    assert_eq!(FailureKind::from_code(1605), FailureKind::NotInstalled);
    assert_eq!(FailureKind::from_code(1603), FailureKind::Fatal);
    assert_eq!(FailureKind::from_code(1234), FailureKind::Other(1234));

    let failure = MsiFailure::new(1603, PathBuf::from(r"C:\Temp\cairn.log"));
    assert_eq!(failure.kind, FailureKind::Fatal);
    assert_eq!(failure.log, PathBuf::from(r"C:\Temp\cairn.log"));
}
