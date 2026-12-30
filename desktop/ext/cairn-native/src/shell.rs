// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use cairn_desktop::{os, rename};
use cairn_protocol::message::{FileRowData, FolderIdentity, RowIdentity};
use nsh_core::prelude::*;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, JsObject)]
#[prop(tag = "kind")]
pub enum IndexedIdentity {
    Drive {
        serial: u32,
        reference: String,
        created: String,
    },
    Folder {
        identity: String,
    },
    Unavailable {
        code: i32,
    },
}

impl IndexedIdentity {
    pub(super) fn from_row(row: &FileRowData) -> Option<Self> {
        Some(match row.identity? {
            RowIdentity::Ntfs { serial } => Self::Drive {
                serial,
                reference: row.frn.to_string(),
                created: row.created_ts.to_string(),
            },
            RowIdentity::Folder(FolderIdentity::Known { volume, file_id }) => Self::Folder {
                identity: os::RecycleIdentity {
                    volume,
                    file_id,
                    created: u64::try_from(row.created_ts).ok()?,
                }
                .key(),
            },
            RowIdentity::Folder(FolderIdentity::Unavailable(code)) => Self::Unavailable { code },
        })
    }
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct IndexedTarget {
    pub path: String,
    pub indexed: IndexedIdentity,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RecycleTarget {
    pub path: String,
    pub identity: String,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
#[prop(tag = "kind")]
pub enum RenameOutcome {
    Renamed,
    Cancelled,
    InvalidName { message: String },
    OperationFailed { message: String },
}

fn read_target(path: &str, language: &str) -> Result<os::RecycleIdentity, String> {
    os::recycle_identity(path).map_err(|error| {
        super::locale::file_error(
            language,
            os::BinErrorKind::identity_error(&error),
            &[path.to_owned()],
        )
    })
}

fn changed(language: &str, path: &str) -> String {
    super::locale::item_error(language, "trash_changed", &[path.to_owned()])
}

fn prepare_target(target: IndexedTarget, language: &str) -> Result<RecycleTarget, String> {
    let IndexedTarget { path, indexed } = target;
    let identity = match indexed {
        IndexedIdentity::Unavailable { code } => {
            let error = std::io::Error::from_raw_os_error(code);
            return Err(super::locale::file_error(
                language,
                os::BinErrorKind::identity_error(&error),
                &[path],
            ));
        }
        IndexedIdentity::Drive {
            serial,
            reference,
            created,
        } => {
            let id = read_target(&path, language)?;
            let ntfs_serial_low = id.volume as u32;
            if serial != ntfs_serial_low
                || reference != id.file_id.to_string()
                || created != id.created.to_string()
            {
                return Err(changed(language, &path));
            }
            id.key()
        }
        IndexedIdentity::Folder { identity } => {
            if read_target(&path, language)?.key() != identity {
                return Err(changed(language, &path));
            }
            identity
        }
    };
    Ok(RecycleTarget { path, identity })
}

/// Explorer commands acting on the selected search result.
#[module]
pub struct Shell;

fn shell_outcome(
    language: &str,
    result: Result<(), os::BinOperationError>,
) -> Result<bool, String> {
    match result {
        Ok(()) => Ok(true),
        Err(os::BinOperationError::Cancelled) => Ok(false),
        Err(os::BinOperationError::Failed { kind, items, .. }) => {
            Err(super::locale::file_error(language, kind, &items))
        }
    }
}

#[module]
impl Shell {
    /// Requests an explicit service start. Cancelling the UAC prompt leaves the window open.
    pub async fn start_service() -> Result<bool, String> {
        if !cfg!(feature = "application") {
            return Err("Service control requires Cairn.exe".into());
        }
        match tokio::task::spawn_blocking(cairn_desktop::service::start)
            .await
            .map_err(|error| error.to_string())?
        {
            Ok(()) => Ok(true),
            Err(cairn_desktop::elevation::ElevationError::Cancelled) => Ok(false),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Checks the indexed selection and freezes its volume and file IDs before starting undo.
    pub async fn trash_targets(
        items: Vec<IndexedTarget>,
        language: String,
    ) -> Result<Vec<RecycleTarget>, String> {
        tokio::task::spawn_blocking(move || {
            items
                .into_iter()
                .map(|item| prepare_target(item, &language))
                .collect()
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// Submits the batch only if all original entries still match.
    pub async fn trash(targets: Vec<RecycleTarget>, language: String) -> Result<bool, String> {
        let owner = os::active_window_handle();
        tokio::task::spawn_blocking(move || {
            let batch: Vec<_> = targets
                .iter()
                .map(|target| os::RecycleTarget {
                    path: &target.path,
                    identity: &target.identity,
                })
                .collect();
            shell_outcome(&language, os::delete_to_recycle_bin(&batch, owner))
        })
        .await
        .map_err(|err| err.to_string())?
    }

    /// Opens the selected file or folder using its registered handler.
    pub async fn open(path: String, language: String) -> Result<(), String> {
        tokio::task::spawn_blocking(move || {
            os::open_file(&path).map_err(|error| super::locale::open_message(&language, &error))
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// Opens the parent directory and selects the item.
    pub async fn reveal(path: String) -> Result<(), String> {
        tokio::task::spawn_blocking(move || {
            os::open_folder_and_select(&path).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Opens the native properties sheet.
    pub async fn properties(path: String) -> Result<(), String> {
        tokio::task::spawn_blocking(move || {
            os::show_properties_dialog(&path).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Reports filename validation separately from a failed Windows operation.
    pub async fn rename(
        path: String,
        proposed: String,
        language: String,
    ) -> Result<RenameOutcome, String> {
        let Some(current) = Path::new(&path).file_name().and_then(|name| name.to_str()) else {
            return Ok(RenameOutcome::OperationFailed {
                message: super::locale::Locale::text(language, "rename_error_shell".into())?,
            });
        };
        let name = match rename::validate_name(current, &proposed) {
            Ok(name) => name,
            Err(rename::RenameError::Unchanged) => return Ok(RenameOutcome::Cancelled),
            Err(reason) => {
                return Ok(RenameOutcome::InvalidName {
                    message: super::locale::rename_message(&language, &reason),
                });
            }
        };
        let result = tokio::task::spawn_blocking(move || os::rename_path(Path::new(&path), &name))
            .await
            .map_err(|error| error.to_string())?;
        Ok(match result {
            Ok(()) => RenameOutcome::Renamed,
            Err(rename::RenameError::Cancelled) => RenameOutcome::Cancelled,
            Err(reason) => RenameOutcome::OperationFailed {
                message: super::locale::rename_message(&language, &reason),
            },
        })
    }
}

#[cfg(all(test, windows))]
#[path = "../../../../crates/tests/cairn-native/shell/tests.rs"]
mod tests;
