// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{BinOperationError, RecycleTarget, shell_string};
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::UI::Shell::{
    IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SIGDN_FILESYSPATH,
};
use windows_core::{HRESULT, PCWSTR, Ref, Result, implement};

#[derive(Default)]
pub(super) struct RecycleGuard(Arc<OnceLock<BinOperationError>>);

impl RecycleGuard {
    pub(super) fn for_item(&self, target: &RecycleTarget<'_>) -> IFileOperationProgressSink {
        BeforeDelete {
            reported_path: target.path.into(),
            expected: target.identity.into(),
            failure: self.0.clone(),
        }
        .into()
    }

    pub(super) fn check(&self) -> std::result::Result<(), BinOperationError> {
        self.0.get().map_or(Ok(()), |error| Err(error.clone()))
    }
}

#[implement(IFileOperationProgressSink)]
struct BeforeDelete {
    reported_path: String,
    expected: String,
    failure: Arc<OnceLock<BinOperationError>>,
}

impl IFileOperationProgressSink_Impl for BeforeDelete_Impl {
    fn PreDeleteItem(&self, _: u32, item: Ref<'_, IShellItem>) -> Result<()> {
        let item = item.ok()?;
        // SAFETY: the Shell owns the callback item; shell_string frees the returned CoTaskMem buffer.
        let path = unsafe { shell_string(item.GetDisplayName(SIGDN_FILESYSPATH)?) };
        let target = RecycleTarget {
            path: &path,
            identity: &self.expected,
        };
        target.verify().map_err(|error| {
            let error = match error {
                BinOperationError::Failed { kind, reason, .. } => BinOperationError::Failed {
                    kind,
                    reason,
                    items: vec![self.reported_path.clone()],
                },
                other => other,
            };
            self.failure.get_or_init(|| error);
            E_ABORT.into()
        })
    }

    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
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
            let operation: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_ALL).unwrap();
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
}
