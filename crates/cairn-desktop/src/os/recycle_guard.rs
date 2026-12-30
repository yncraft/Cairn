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
#[path = "../../../tests/cairn-desktop/os/recycle_guard/tests.rs"]
mod tests;
