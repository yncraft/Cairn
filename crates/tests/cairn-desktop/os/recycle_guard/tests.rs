// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::os::{BinErrorKind, recycle_identity, shell_item_from_path};

#[test]
fn shell_callback_rejects_replacement_after_batch_validation() {
    let _sta = windows::core::init_sta().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.txt");
    let path = file.to_str().unwrap();
    std::fs::write(&file, "a").unwrap();
    let item = shell_item_from_path(path).unwrap();
    let id = recycle_identity(path).unwrap().key();
    let guard = RecycleGuard::default();
    let sink = guard.for_item(&RecycleTarget {
        path,
        identity: &id,
    });
    // SAFETY: the test invokes the callback directly with a live item, without executing a delete.
    unsafe { sink.PreDeleteItem(0, &item) }.unwrap();
    std::fs::rename(&file, dir.path().join("old.txt")).unwrap();
    std::fs::write(&file, "b").unwrap();
    // SAFETY: the original item and sink still belong to this STA.
    let error = unsafe { sink.PreDeleteItem(0, &item) }
        .expect_err("the path now points to a different file");
    assert_eq!(error.code(), E_ABORT);
    assert!(matches!(
        guard.check(),
        Err(BinOperationError::Failed {
            kind: BinErrorKind::SelectionChanged,
            ..
        })
    ));
}

#[test]
fn shell_stops_at_a_replaced_item_after_processing_an_earlier_item() {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::UI::Shell::{FOF_NO_UI, FileOperation, IFileOperation};

    let _sta = windows::core::init_sta().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let files = ["first.txt", "second.txt", "last.txt"].map(|name| dir.path().join(name));
    let guard = RecycleGuard::default();
    // SAFETY: this STA owns the operation and only queues files in its private temp directory.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).unwrap();
        operation.SetOperationFlags(FOF_NO_UI).unwrap();
        for file in &files {
            std::fs::write(file, "original").unwrap();
            let path = file.to_str().unwrap();
            let item = shell_item_from_path(path).unwrap();
            let id = recycle_identity(path).unwrap().key();
            let sink = guard.for_item(&RecycleTarget {
                path,
                identity: &id,
            });
            operation.DeleteItem(&item, &sink).unwrap();
        }
        std::fs::rename(&files[1], dir.path().join("old.txt")).unwrap();
        std::fs::write(&files[1], "replacement").unwrap();
        let result = operation.PerformOperations();
        assert!(result.is_err() || operation.GetAnyOperationsAborted().unwrap().as_bool());
    }
    assert!(
        matches!(guard.check(), Err(BinOperationError::Failed { kind: BinErrorKind::SelectionChanged, items, .. }) if items == [files[1].to_str().unwrap()])
    );
    assert!(!files[0].try_exists().unwrap());
    assert_eq!(std::fs::read_to_string(&files[1]).unwrap(), "replacement");
    assert_eq!(std::fs::read_to_string(&files[2]).unwrap(), "original");
}

#[test]
fn shell_callback_reports_caller_path_when_queued_through_short_path() {
    use windows::Win32::Storage::FileSystem::GetShortPathNameW;

    let _sta = windows::core::init_sta().unwrap();
    let root = tempfile::tempdir().unwrap();
    let long_dir = root.path().join("runneradmin_long_directory_name");
    std::fs::create_dir(&long_dir).unwrap();
    let file = long_dir.join("target.txt");
    std::fs::write(&file, "original").unwrap();

    let wide: Vec<u16> = crate::win32::to_wide_literal(file.to_str().unwrap());
    // SAFETY: querying the required buffer length with a null output buffer is standard Win32 usage.
    let required = unsafe { GetShortPathNameW(PCWSTR(wide.as_ptr()), None) } as usize;
    assert!(required > 0);
    let mut short_buf = vec![0u16; required];
    // SAFETY: short_buf has the exact capacity reported by GetShortPathNameW.
    let written =
        unsafe { GetShortPathNameW(PCWSTR(wide.as_ptr()), Some(&mut short_buf)) } as usize;
    assert!(written > 0);
    let short_path = String::from_utf16_lossy(&short_buf[..written]);

    let item = shell_item_from_path(&short_path).unwrap();
    let id = recycle_identity(&short_path).unwrap().key();
    let guard = RecycleGuard::default();
    let sink = guard.for_item(&RecycleTarget {
        path: &short_path,
        identity: &id,
    });
    std::fs::rename(&file, long_dir.join("old.txt")).unwrap();
    std::fs::write(&file, "replacement").unwrap();
    // SAFETY: the item and sink belong to this STA and PreDeleteItem performs no delete.
    let error = unsafe { sink.PreDeleteItem(0, &item) }
        .expect_err("the replaced file must fail verification even via an 8.3 path");
    assert_eq!(error.code(), E_ABORT);
    assert!(matches!(
        guard.check(),
        Err(BinOperationError::Failed {
            kind: BinErrorKind::SelectionChanged,
            items,
            ..
        }) if items == [short_path]
    ));
}
