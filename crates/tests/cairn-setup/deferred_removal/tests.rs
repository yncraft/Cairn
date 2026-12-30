// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::cleanup_residuals;
use crate::fs_cleanup::remove_tree_leftovers;
use std::path::{Path, PathBuf};

fn share_delete_file(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .append(true)
        .share_mode(
            windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ
                | windows_sys::Win32::Storage::FileSystem::FILE_SHARE_WRITE
                | windows_sys::Win32::Storage::FileSystem::FILE_SHARE_DELETE,
        )
        .open(path)
        .expect("hold the file the way a running logger does")
}

fn worker_outcome(paths: &[PathBuf], result: &Path) -> String {
    let status = super::cleanup_command(paths, 0, Path::new("CairnSetup.exe"), result)
        .status()
        .expect("run the cleanup worker");
    assert!(status.success(), "worker exited with {status}");
    std::fs::read_to_string(result).expect("worker status")
}

fn host_data_tree(root: &Path) -> PathBuf {
    let data = root.join("io.github.zyyyyynnn.cairn.setup");
    std::fs::create_dir_all(data.join("logs")).expect("data dir");
    std::fs::write(data.join("storage.json"), b"{}").expect("stored preferences");
    std::fs::write(data.join("logs").join("app.log"), b"line").expect("open log");
    data
}

#[test]
fn the_running_installer_is_not_a_cleanup_residual() {
    let remaining = vec!["Cairn.exe".to_string(), "CairnUninstall.exe".to_string()];
    assert_eq!(
        cleanup_residuals(&remaining, Some("cairnuninstall.exe")),
        vec!["Cairn.exe".to_string()]
    );
    assert_eq!(
        cleanup_residuals(
            &["CairnUninstall.exe".to_string()],
            Some("CairnUninstall.exe")
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        cleanup_residuals(&["Cairn.exe".to_string()], None),
        vec!["Cairn.exe".to_string()]
    );
}

fn lock_file(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .expect("lock the product file against deletion")
}

#[test]
fn the_synchronous_pass_removes_free_files_and_keeps_the_locked_one() {
    let temp = tempfile::tempdir().expect("temp dir");
    let install = temp.path().join("Cairn");
    std::fs::create_dir_all(&install).expect("install dir");
    let locked_path = install.join("Cairn.exe");
    std::fs::write(&locked_path, b"MZ locked").expect("locked product file");
    std::fs::write(install.join("CairnCli.exe"), b"MZ free").expect("free product file");
    let _lock = lock_file(&locked_path);

    let remaining = super::remove_install_folder_now(&install);
    assert_eq!(remaining.files, vec!["Cairn.exe".to_string()]);
    assert!(!remaining.folder_remaining);
    assert!(locked_path.is_file(), "the locked file must survive");
    assert!(
        !install.join("CairnCli.exe").exists(),
        "an unlocked product file is removed immediately"
    );
    assert!(install.is_dir(), "the folder stays while a file remains");
}

#[test]
fn the_deferred_worker_records_complete_when_nothing_is_locked() {
    let temp = tempfile::tempdir().expect("temp dir");
    let install = temp.path().join("Cairn");
    std::fs::create_dir_all(&install).expect("install dir");
    std::fs::write(install.join("Cairn.exe"), b"MZ").expect("product file");
    std::fs::write(install.join("CairnCli.exe"), b"MZ").expect("product file");
    let result = temp.path().join("cleanup-status.log");
    let paths = vec![
        install.join("Cairn.exe"),
        install.join("CairnCli.exe"),
        install.clone(),
    ];

    assert_eq!(worker_outcome(&paths, &result), "complete");
    assert!(!install.exists(), "the empty install folder is removed");
}

#[test]
fn the_deferred_worker_records_pending_when_a_file_stays_locked() {
    let temp = tempfile::tempdir().expect("temp dir");
    let install = temp.path().join("Cairn");
    std::fs::create_dir_all(&install).expect("install dir");
    let locked_path = install.join("Cairn.exe");
    std::fs::write(&locked_path, b"MZ").expect("product file");
    let _lock = lock_file(&locked_path);
    let result = temp.path().join("cleanup-status.log");
    let paths = vec![locked_path.clone(), install.clone()];

    let outcome = worker_outcome(&paths, &result);
    assert_eq!(
        outcome,
        format!("pending={};{}", locked_path.display(), install.display())
    );
    assert!(locked_path.is_file());
    assert!(install.is_dir(), "a folder holding a file is never forced");
}

#[test]
fn the_deferred_worker_continues_after_the_installer_exited() {
    let temp = tempfile::tempdir().expect("temp dir");
    let install = temp.path().join("Cairn");
    std::fs::create_dir_all(&install).expect("install dir");
    std::fs::write(install.join("Cairn.exe"), b"MZ").expect("product file");
    let result = temp.path().join("cleanup-status.log");
    let paths = vec![install.join("Cairn.exe"), install.clone()];

    let status = super::cleanup_command(&paths, 999_999, Path::new("CairnSetup.exe"), &result)
        .status()
        .expect("run the cleanup worker");

    assert!(status.success(), "worker exited with {status}");
    assert_eq!(
        std::fs::read_to_string(&result).expect("worker status"),
        "complete",
        "an already-exited installer must not block deletion"
    );
    assert!(!install.exists(), "the install folder is removed");
}

#[test]
fn a_tree_this_process_still_writes_to_is_emptied_now_and_removed_after_exit() {
    let temp = tempfile::tempdir().expect("temp dir");
    let data = host_data_tree(temp.path());
    let log = data.join("logs").join("app.log");
    let _open_log = share_delete_file(&log);

    let held = remove_tree_leftovers(&data).expect("empty the data tree");
    assert_eq!(
        held,
        [log.clone(), data.join("logs"), data.clone(),],
        "the open log, and only the folders holding it, is left for the worker"
    );
    assert!(
        !data.join("storage.json").exists(),
        "everything this process does not hold is removed now"
    );
    drop(_open_log);
    assert!(!log.exists(), "the released log disappears on its own");
    let result = temp.path().join("data-cleanup-status.log");

    assert_eq!(worker_outcome(&held, &result), "complete");
    assert!(
        !data.exists(),
        "the data directory is gone once this process released it"
    );
}

#[test]
fn a_file_no_other_process_may_delete_is_left_with_its_folders() {
    let temp = tempfile::tempdir().expect("temp dir");
    let data = host_data_tree(temp.path());
    let log = data.join("logs").join("app.log");
    let _lock = lock_file(&log);

    let held = remove_tree_leftovers(&data).expect("empty the data tree");
    assert_eq!(
        held,
        [log.clone(), data.join("logs"), data.clone()],
        "an entry that cannot even be opened for deletion is not an error"
    );
    assert!(log.is_file());
}

#[test]
fn the_worker_removes_a_swapped_folder_as_a_link_and_never_its_target() {
    let temp = tempfile::tempdir().expect("temp dir");
    let data = host_data_tree(temp.path());
    let outside = temp.path().join("Outside");
    std::fs::create_dir_all(&outside).expect("outside dir");
    std::fs::write(outside.join("keep.txt"), b"kept").expect("outside file");
    remove_tree_leftovers(&data).expect("empty the data tree");
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&data)
        .arg(&outside)
        .status()
        .expect("mklink /J");
    assert!(status.success(), "mklink failed: {status}");
    let result = temp.path().join("data-cleanup-status.log");

    assert_eq!(
        worker_outcome(std::slice::from_ref(&data), &result),
        "complete"
    );
    assert!(!data.exists(), "the link is removed");
    assert!(
        outside.join("keep.txt").is_file(),
        "the target is untouched"
    );
}

#[test]
fn a_tree_with_nothing_held_needs_no_worker() {
    let temp = tempfile::tempdir().expect("temp dir");
    let data = host_data_tree(temp.path());

    assert_eq!(
        remove_tree_leftovers(&data).expect("empty the data tree"),
        Vec::<PathBuf>::new()
    );
    assert!(!data.exists());
}

#[test]
fn a_non_product_leftover_keeps_the_install_folder_reported() {
    let temp = tempfile::tempdir().expect("temp dir");
    let install = temp.path().join("Cairn");
    std::fs::create_dir_all(&install).expect("install dir");
    std::fs::write(install.join("leftover.tmp"), b"stray").expect("stray file");

    let remaining = super::remove_install_folder_now(&install);
    assert!(remaining.files.is_empty());
    assert!(remaining.folder_remaining);
    assert!(install.is_dir());

    let warning = super::DeferredCleanup {
        residual_files: remaining.files,
        folder_remaining: remaining.folder_remaining,
        result_path: None,
    }
    .residual_warning()
    .expect("a surviving folder is a residual");
    assert!(warning.contains("the folder remains"), "{warning}");
    assert!(!warning.contains('<'), "no file-name sentinel: {warning}");
}

#[test]
fn a_clean_synchronous_pass_reports_no_residual() {
    assert_eq!(super::DeferredCleanup::default().residual_warning(), None);
    let warning = super::DeferredCleanup {
        residual_files: vec!["Cairn.exe".to_string()],
        folder_remaining: false,
        result_path: None,
    }
    .residual_warning()
    .expect("a surviving product file is a residual");
    assert!(
        warning.contains("1 product files remain (Cairn.exe)"),
        "{warning}"
    );
}
