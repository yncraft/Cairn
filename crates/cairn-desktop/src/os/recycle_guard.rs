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
    pub(super) fn for_item(&self, identity: &str) -> IFileOperationProgressSink {
        BeforeDelete {
            expected: identity.into(),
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
        let sink = guard.for_item(&id);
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
                let sink = guard.for_item(&recycle_identity(path).unwrap().key());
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
}
