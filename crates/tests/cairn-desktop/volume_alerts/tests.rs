// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

fn volume(drive_letter: char, status: VolumeState) -> VolumeStatusSummary {
    VolumeStatusSummary {
        drive_letter,
        volume_guid: format!("guid-{drive_letter}"),
        status,
        indexed_count: 1,
        usn_enabled: true,
    }
}

#[test]
fn degraded_volume_monitor_suppresses_brief_rebuilds_and_deduplicates_alerts() {
    let mut monitor = VolumeAlertMonitor::default();
    let t0 = Instant::now();

    monitor.observe(&[volume('C', VolumeState::CatchingUp(25))], t0);
    assert_eq!(monitor.pop_next(), None);

    monitor.observe(&[volume('C', VolumeState::Rebuilding)], t0);
    assert_eq!(
        monitor.pop_next(),
        None,
        "normal brief startup rebuild must stay silent"
    );

    monitor.observe(
        &[volume('C', VolumeState::Rebuilding)],
        t0 + Duration::from_secs(10),
    );
    assert_eq!(monitor.pop_next(), None);

    monitor.observe(
        &[volume('C', VolumeState::Rebuilding)],
        t0 + REBUILD_ALERT_GRACE,
    );
    assert_eq!(
        monitor.pop_next(),
        Some(DegradedVolumeNotice {
            drive: 'C',
            kind: DegradedVolumeAlertKind::RebuildingStalled,
        })
    );

    monitor.observe(
        &[volume('C', VolumeState::Rebuilding)],
        t0 + Duration::from_secs(30),
    );
    assert_eq!(
        monitor.pop_next(),
        None,
        "stalled alert must fire once per occurrence"
    );

    monitor.observe(
        &[volume('C', VolumeState::Synced)],
        t0 + Duration::from_secs(31),
    );
    assert_eq!(monitor.pop_next(), None);

    monitor.observe(
        &[volume('C', VolumeState::Offline)],
        t0 + Duration::from_secs(32),
    );
    assert_eq!(
        monitor.pop_next(),
        Some(DegradedVolumeNotice {
            drive: 'C',
            kind: DegradedVolumeAlertKind::Offline,
        })
    );

    monitor.observe(
        &[volume('C', VolumeState::SnapshotMode)],
        t0 + Duration::from_secs(33),
    );
    assert_eq!(
        monitor.pop_next(),
        Some(DegradedVolumeNotice {
            drive: 'C',
            kind: DegradedVolumeAlertKind::SnapshotMode,
        })
    );
}

#[test]
fn starting_a_rebuild_clears_prior_alerts_for_that_drive() {
    let mut monitor = VolumeAlertMonitor::default();
    let now = Instant::now();
    monitor.observe(&[volume('D', VolumeState::Offline)], now);
    monitor.observe(&[volume('D', VolumeState::Rebuilding)], now);
    assert_eq!(monitor.pop_next(), None);
    monitor.observe(&[volume('D', VolumeState::Offline)], now);
    assert_eq!(
        monitor.pop_next().unwrap().kind,
        DegradedVolumeAlertKind::Offline
    );
}

#[test]
fn simultaneously_degraded_volumes_queue_without_dropping_and_prune_on_recovery() {
    let mut monitor = VolumeAlertMonitor::default();
    let t0 = Instant::now();

    monitor.observe(
        &[
            volume('C', VolumeState::Offline),
            volume('D', VolumeState::SnapshotMode),
            volume('E', VolumeState::Offline),
        ],
        t0,
    );

    assert_eq!(
        monitor.pop_next(),
        Some(DegradedVolumeNotice {
            drive: 'C',
            kind: DegradedVolumeAlertKind::Offline,
        })
    );

    monitor.observe(
        &[
            volume('C', VolumeState::Offline),
            volume('D', VolumeState::Synced),
            volume('E', VolumeState::Offline),
        ],
        t0 + Duration::from_secs(1),
    );

    assert_eq!(
        monitor.pop_next(),
        Some(DegradedVolumeNotice {
            drive: 'E',
            kind: DegradedVolumeAlertKind::Offline,
        })
    );
    assert_eq!(monitor.pop_next(), None);
}
