// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{
    PropertyExtractFailure, PropertyExtractFailureKind, PropertyExtractResult, PropertyExtractTask,
    PropertyExtraction, SourceId, VolumeState, WorkerBatchSummary,
};
use cairn_core::property_store::RecordPropertyData;

#[test]
fn worker_batch_summary_keeps_the_worker_stdout_wire_shape() {
    let summary = WorkerBatchSummary {
        processed: 3,
        failed: 1,
    };
    let json = serde_json::to_string(&summary).expect("serialize");
    assert_eq!(json, r#"{"processed":3,"failed":1}"#);
    assert!(summary.is_partial());
    assert!(!WorkerBatchSummary::default().is_partial());
}

#[test]
fn property_extract_result_serializes_its_explicit_outcome() {
    let result = PropertyExtractResult {
        source_id: SourceId(1),
        record_key: 2,
        modified_ts: 3,
        extraction: PropertyExtraction::NoProperties,
    };
    let json = serde_json::to_string(&result).expect("serialize");
    assert_eq!(
        json,
        r#"{"source_id":1,"record_key":2,"modified_ts":3,"extraction":{"outcome":"no_properties"}}"#
    );
    let decoded: PropertyExtractResult = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(decoded, result);

    let found = PropertyExtraction::Found {
        properties: RecordPropertyData {
            length_ms: Some(5),
            author: Some("Cairn".to_string()),
            tags: None,
            dimensions: Some((320, 240)),
            framerate_mfps: None,
        },
    };
    assert_eq!(
        serde_json::to_string(&found).expect("serialize"),
        r#"{"outcome":"found","properties":{"length_ms":5,"author":"Cairn","tags":null,"dimensions":[320,240],"framerate_mfps":null}}"#
    );

    let failed = PropertyExtraction::Failed {
        error: PropertyExtractFailure::new(
            PropertyExtractFailureKind::AccessDenied,
            "access is denied",
        ),
    };
    assert_eq!(
        serde_json::to_string(&failed).expect("serialize"),
        r#"{"outcome":"failed","error":{"kind":"access_denied","message":"access is denied"}}"#
    );
    assert_eq!(
        serde_json::from_str::<PropertyExtraction>(
            &serde_json::to_string(&failed).expect("serialize")
        )
        .expect("deserialize"),
        failed
    );

    let task = PropertyExtractTask {
        source_id: SourceId(1),
        record_key: 2,
        modified_ts: 3,
        path: r"C:\clip.mp4".to_string(),
    };
    let decoded: PropertyExtractTask =
        serde_json::from_str(&serde_json::to_string(&task).expect("serialize"))
            .expect("deserialize");
    assert_eq!(decoded, task);
}

#[test]
fn volume_state_keys_are_unique_and_stable() {
    let states = [
        (VolumeState::Synced, "synced"),
        (VolumeState::CatchingUp(42), "catching_up"),
        (VolumeState::Rebuilding, "rebuilding"),
        (VolumeState::Offline, "offline"),
        (VolumeState::SnapshotMode, "snapshot_mode"),
    ];

    let mut keys: Vec<&str> = Vec::new();
    for (state, expected) in states {
        assert_eq!(state.state_key(), expected);
        assert_eq!(
            state.progress_percent(),
            (expected == "catching_up").then_some(42)
        );
        keys.push(state.state_key());
    }
    keys.sort();
    let before = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), before, "each state must map to a distinct key");
}

#[test]
fn only_synced_state_carries_no_staleness_annotation() {
    assert!(!VolumeState::Synced.is_stale());
    assert!(VolumeState::is_synced(&VolumeState::Synced));
    for state in [
        VolumeState::CatchingUp(0),
        VolumeState::Rebuilding,
        VolumeState::Offline,
        VolumeState::SnapshotMode,
    ] {
        assert!(
            state.is_stale(),
            "{state:?} must be annotated as possibly stale"
        );
    }
}
