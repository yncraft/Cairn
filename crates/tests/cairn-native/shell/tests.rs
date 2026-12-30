// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn rename_distinguishes_an_invalid_name_from_an_unavailable_source() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let path = std::env::current_exe().unwrap().join("notes.txt");
    let rename = |name: &str| {
        runtime
            .block_on(Shell::rename(
                path.to_string_lossy().into_owned(),
                name.into(),
                "en-US".into(),
            ))
            .unwrap()
    };
    assert!(matches!(
        rename("CON.txt"),
        RenameOutcome::InvalidName { .. }
    ));
    assert!(matches!(
        rename("report.txt"),
        RenameOutcome::OperationFailed { .. }
    ));
    assert_eq!(rename("notes.txt"), RenameOutcome::Cancelled);
}

#[test]
fn preflight_checks_source_identity_and_names_the_changed_item() {
    let path = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let id = os::recycle_identity(&path).unwrap();
    let target = |indexed| IndexedTarget {
        path: path.clone(),
        indexed,
    };
    let serial = id.volume as u32;
    let drive = |volume, file_id: u128, created: u64| {
        IndexedIdentity::from_row(&FileRowData {
            identity: Some(RowIdentity::Ntfs { serial: volume }),
            frn: file_id.try_into().unwrap(),
            created_ts: created as i64,
            ..Default::default()
        })
        .unwrap()
    };
    let listed = |identity| {
        IndexedIdentity::from_row(&FileRowData {
            source_id: crate::SourceId(2000),
            identity: Some(RowIdentity::Folder(identity)),
            created_ts: id.created as i64,
            ..Default::default()
        })
        .unwrap()
    };
    for indexed in [
        drive(serial, id.file_id, id.created),
        listed(FolderIdentity::Known {
            volume: id.volume,
            file_id: id.file_id,
        }),
    ] {
        assert_eq!(
            prepare_target(target(indexed), "en-US").unwrap().identity,
            id.key()
        );
    }
    let denied =
        prepare_target(target(listed(FolderIdentity::Unavailable(5))), "zh-CN").unwrap_err();
    assert!(denied.contains("访问被拒绝") && denied.contains(&path));
    let replacement = os::RecycleIdentity {
        file_id: id.file_id ^ 1,
        ..id
    };
    for indexed in [
        drive(serial ^ 1, id.file_id, id.created),
        drive(serial, id.file_id, id.created - 1),
        drive(serial, replacement.file_id, id.created),
        listed(FolderIdentity::Known {
            volume: replacement.volume,
            file_id: replacement.file_id,
        }),
    ] {
        let error = prepare_target(target(indexed), "zh-CN").unwrap_err();
        assert!(error.contains(&path) && error.contains("重新选择"));
    }
    let missing = format!("{path}.missing");
    let error = read_target(&missing, "en-US").unwrap_err();
    assert!(
        error.contains(&missing)
            && error.contains("The selection changed")
            && error.contains("Select the items again")
    );
}
