// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::os_text::extract_extension_lower;

#[test]
fn every_failure_classifier_keeps_its_remedy() {
    for (reason, kind) in [
        ("PerformOperations: 0x80270021", BinErrorKind::AccessDenied),
        ("PerformOperations: 0x80270022", BinErrorKind::AccessDenied),
        ("PerformOperations: 0x8027003f", BinErrorKind::ReadOnly),
        ("PerformOperations: 0x80270029", BinErrorKind::Conflict),
        ("PerformOperations: 0x8027002c", BinErrorKind::Conflict),
        ("PerformOperations: 0x8027001e", BinErrorKind::PathTooDeep),
        ("PerformOperations: 0x80270038", BinErrorKind::PathTooLong),
        ("perform: path too long", BinErrorKind::PathTooLong),
        ("Access is denied. (os error 5)", BinErrorKind::AccessDenied),
        (
            "x.txt is no longer in the Recycle Bin",
            BinErrorKind::MissingItem,
        ),
        (
            "the original location is not absolute: X:\\",
            BinErrorKind::OriginalLocation,
        ),
        ("no item could be deleted", BinErrorKind::NoItems),
        ("some items could not be deleted", BinErrorKind::Generic),
    ] {
        assert_eq!(BinErrorKind::from_reason(reason), kind, "{reason}");
    }
    assert_eq!(
        BinOperationError::failed("no item could be restored", Vec::new()).kind(),
        Some(BinErrorKind::NoItems),
        "the constructor must carry the classified kind"
    );
}

#[test]
fn empty_payload_paths_still_get_distinct_identity_keys() {
    let mut first = RecycleBinItem {
        name: "a.txt".into(),
        name_lower: "a.txt".into(),
        extension_lower: "txt".into(),
        original_dir: r"C:\work".into(),
        original_dir_lower: r"c:\work".into(),
        fs_path: String::new(),
        deleted_ts: 10,
        size: 1,
        is_dir: false,
    };
    let second = RecycleBinItem {
        name: "b.txt".into(),
        deleted_ts: 10,
        ..first.clone()
    };
    assert_ne!(first.identity_key(), second.identity_key());
    let mut same_name = second.clone();
    same_name.name = first.name.clone();
    same_name.size = 2;
    assert_ne!(first.identity_key(), same_name.identity_key());
    let stable = first.identity_key();
    first.deleted_ts = 11;
    assert_ne!(stable, first.identity_key());
}

#[test]
fn extract_extension_lower_handles_edge_cases() {
    assert_eq!(extract_extension_lower("file.txt"), "txt");
    assert_eq!(extract_extension_lower("FILE.TXT"), "txt");
    assert_eq!(extract_extension_lower("archive.tar.gz"), "gz");
    assert_eq!(extract_extension_lower("no_extension"), "");
    assert_eq!(extract_extension_lower("trailing_dot."), "");
    assert_eq!(extract_extension_lower(".gitignore"), "gitignore");
    assert_eq!(extract_extension_lower("."), "");
    assert_eq!(extract_extension_lower(".."), "");
    assert_eq!(extract_extension_lower(""), "");
    assert_eq!(extract_extension_lower("文档.DOCX"), "docx");
}

#[test]
fn a_shortcut_extension_survives_a_display_name_that_hides_it() {
    assert_eq!(
        recycle_bin_extension_lower(
            "Grok Bot",
            r"C:\$Recycle.Bin\S-1-5-21-1\$R1EJI7X.lnk",
            false
        ),
        "lnk"
    );
    assert_eq!(
        recycle_bin_extension_lower("photo.png", r"C:\$Recycle.Bin\S-1\$R2.png", false),
        "png"
    );
    assert_eq!(
        recycle_bin_extension_lower("payload", r"C:\$Recycle.Bin\S-1\$R3", false),
        ""
    );
    assert_eq!(
        recycle_bin_extension_lower("Folder", r"C:\$Recycle.Bin\S-1\$R4", true),
        ""
    );
}

#[test]
fn a_hidden_extension_beats_a_version_like_display_suffix() {
    assert_eq!(
        recycle_bin_extension_lower(
            "Notes v1.2",
            r"C:\$Recycle.Bin\S-1-5-21-1\$R5TXT.txt",
            false
        ),
        "txt"
    );
    assert_eq!(
        recycle_bin_extension_lower("report.pdf", r"C:\$Recycle.Bin\S-1\$R6.docx", false),
        "docx"
    );
    assert_eq!(
        recycle_bin_extension_lower("report.pdf", r"C:\$Recycle.Bin\S-1\$R7", false),
        "pdf"
    );
}

#[cfg(windows)]
#[test]
fn recycle_identity_tracks_the_file_across_a_rename_and_detects_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("selected");
    let moved = temp.path().join("moved");
    std::fs::write(&file, b"same contents").unwrap();
    let id = recycle_identity(file.to_str().unwrap()).unwrap();
    std::fs::rename(&file, &moved).unwrap();
    assert_eq!(id, recycle_identity(moved.to_str().unwrap()).unwrap());
    let missing = recycle_identity(file.to_str().unwrap()).expect_err("old name is gone");
    assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
    std::fs::write(&file, b"same contents").unwrap();
    let replacement = recycle_identity(file.to_str().unwrap()).unwrap();
    assert_ne!(id, replacement);
    let stale = RecycleIdentity {
        created: replacement.created,
        ..id
    };
    let target = RecycleTarget {
        path: file.to_str().unwrap(),
        identity: &stale.key(),
    };
    assert!(matches!(
        target.verify(),
        Err(BinOperationError::Failed {
            kind: BinErrorKind::SelectionChanged,
            ..
        })
    ));
    assert_ne!(id, recycle_identity(temp.path().to_str().unwrap()).unwrap());
}

#[cfg(windows)]
#[test]
fn restore_and_delete_paths_reject_unc_parent_and_relative_forms() {
    assert!(validate_restore_directory(r"C:\work\archive").is_ok());
    assert!(validate_restore_directory(r"\\server\share").is_err());
    assert!(validate_restore_directory(r"//server/share").is_err());
    assert!(validate_restore_directory(r"C:\work\..\escape").is_err());
    assert!(validate_restore_directory(r"relative\dir").is_err());
    assert!(validate_delete_path(r"C:\work\file.txt").is_ok());
    assert!(validate_delete_path(r"//server/share/file.txt").is_err());
    assert!(validate_delete_path(r"C:\work\..\file.txt").is_err());
    assert!(validate_delete_path("file.txt").is_err());
}

#[cfg(windows)]
#[test]
#[ignore = "manual: creates and restores a real Recycle Bin item"]
fn a_deleted_file_lists_and_restores_through_the_shell() {
    let temp = tempfile::tempdir().expect("create the probe directory");
    let dir = temp.path();
    let file = dir.join("cairn-bin-round-trip.txt");
    std::fs::write(&file, b"cairn").expect("create the probe file");
    let path = file.to_string_lossy().into_owned();

    let identity = recycle_identity(&path).unwrap().key();
    delete_to_recycle_bin(
        &[RecycleTarget {
            path: &path,
            identity: &identity,
        }],
        0,
    )
    .expect("move the probe to the bin");
    assert!(!file.exists(), "the probe must leave its original path");

    let listing = list_recycle_bin().expect("list the bin");
    let item = std::sync::Arc::new(
        listing
            .iter()
            .find(|item| item.name == "cairn-bin-round-trip.txt")
            .expect("the probe is listed in the bin")
            .clone(),
    );

    restore_from_recycle_bin(std::slice::from_ref(&item), 0).expect("restore the probe");
    assert!(file.exists(), "restore must put the probe back");

    let listing = list_recycle_bin().expect("list the bin after restore");
    assert!(
        !listing.iter().any(|entry| entry.fs_path == item.fs_path),
        "the restored item must leave the bin"
    );
}

#[cfg(windows)]
#[test]
fn a_rename_writes_the_new_name_and_removes_the_old_one() {
    let temp = tempfile::tempdir().expect("create the probe directory");
    let old = temp.path().join("before.txt");
    std::fs::write(&old, b"cairn").expect("create the probe file");

    rename_path(&old, "after.txt").expect("rename the probe");

    assert!(!old.exists(), "the old name must be gone");
    let new = temp.path().join("after.txt");
    assert_eq!(
        std::fs::read(&new).expect("the probe exists under its new name"),
        b"cairn"
    );
}

#[cfg(windows)]
#[test]
fn renaming_onto_an_existing_name_reports_a_conflict_and_keeps_both_files() {
    let temp = tempfile::tempdir().expect("create the probe directory");
    let source = temp.path().join("source.txt");
    let target = temp.path().join("target.txt");
    std::fs::write(&source, b"source").expect("create the source");
    std::fs::write(&target, b"target").expect("create the target");

    assert_eq!(
        rename_path(&source, "target.txt"),
        Err(RenameError::TargetExists)
    );
    assert_eq!(std::fs::read(&source).expect("source survives"), b"source");
    assert_eq!(std::fs::read(&target).expect("target survives"), b"target");
}

#[cfg(windows)]
#[test]
fn a_case_only_rename_keeps_the_file_and_changes_its_displayed_name() {
    let temp = tempfile::tempdir().expect("create the probe directory");
    let old = temp.path().join("café.txt");
    std::fs::write(&old, b"cairn").expect("create the probe file");

    rename_path(&old, "CAFÉ.txt").expect("a non-ASCII case-only rename");

    assert_eq!(
        std::fs::read(temp.path().join("CAFÉ.txt")).expect("read the file"),
        b"cairn"
    );
    let names: Vec<String> = std::fs::read_dir(temp.path())
        .expect("list the probe directory")
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        vec!["CAFÉ.txt".to_string()],
        "the disk keeps the requested casing"
    );
}
