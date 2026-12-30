// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

#![forbid(unsafe_code)]

//! Deduplicated toast notification queueing for degraded volume states.

use cairn_protocol::status::{VolumeState, VolumeStatusSummary};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

const REBUILD_ALERT_GRACE: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DegradedVolumeAlertKind {
    Offline,
    SnapshotMode,
    RebuildingStalled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DegradedVolumeNotice {
    pub drive: char,
    pub kind: DegradedVolumeAlertKind,
}

#[derive(Default)]
pub struct VolumeAlertMonitor {
    rebuilding_since: HashMap<char, Instant>,
    announced: HashMap<char, DegradedVolumeAlertKind>,
    pending: VecDeque<DegradedVolumeNotice>,
}

impl VolumeAlertMonitor {
    pub fn observe(&mut self, volumes: &[VolumeStatusSummary], now: Instant) {
        let mut active_drives = HashSet::with_capacity(volumes.len());

        for vol in volumes {
            let drive = vol.drive_letter.to_ascii_uppercase();
            active_drives.insert(drive);
            match vol.status {
                VolumeState::Synced | VolumeState::CatchingUp(_) => {
                    self.rebuilding_since.remove(&drive);
                    self.announced.remove(&drive);
                    self.pending.retain(|notice| notice.drive != drive);
                }
                VolumeState::Offline => {
                    self.rebuilding_since.remove(&drive);
                    self.enqueue_once(drive, DegradedVolumeAlertKind::Offline);
                }
                VolumeState::SnapshotMode => {
                    self.rebuilding_since.remove(&drive);
                    self.enqueue_once(drive, DegradedVolumeAlertKind::SnapshotMode);
                }
                VolumeState::Rebuilding => {
                    let started = *self.rebuilding_since.entry(drive).or_insert_with(|| {
                        self.announced.remove(&drive);
                        self.pending.retain(|notice| notice.drive != drive);
                        now
                    });
                    if now.saturating_duration_since(started) >= REBUILD_ALERT_GRACE {
                        self.enqueue_once(drive, DegradedVolumeAlertKind::RebuildingStalled);
                    }
                }
            }
        }

        self.rebuilding_since
            .retain(|drive, _| active_drives.contains(drive));
        self.announced
            .retain(|drive, _| active_drives.contains(drive));
        self.pending
            .retain(|notice| active_drives.contains(&notice.drive));
    }

    pub fn pop_next(&mut self) -> Option<DegradedVolumeNotice> {
        self.pending.pop_front()
    }

    fn enqueue_once(&mut self, drive: char, kind: DegradedVolumeAlertKind) {
        if self.announced.get(&drive).copied() != Some(kind) {
            self.announced.insert(drive, kind);
            self.pending.retain(|notice| notice.drive != drive);
            self.pending.push_back(DegradedVolumeNotice { drive, kind });
        }
    }
}

#[cfg(test)]
#[path = "../../tests/cairn-desktop/volume_alerts/tests.rs"]
mod tests;
