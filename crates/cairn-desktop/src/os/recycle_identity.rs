// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

/// Windows identity captured from one open handle before a deferred shell operation.
#[derive(Debug, PartialEq, Eq)]
pub struct RecycleIdentity {
    pub volume: u64,
    pub file_id: u128,
    pub created: u64,
}

impl RecycleIdentity {
    pub fn key(&self) -> String {
        format!(
            "{:016x}:{:032x}:{:016x}",
            self.volume, self.file_id, self.created
        )
    }
}

/// Reads the selected directory entry itself, including a link rather than its target.
pub fn recycle_identity(path: &str) -> std::io::Result<RecycleIdentity> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        super::validate_delete_path(path).map_err(std::io::Error::other)?;
        let entry = file_entry::read_entry(std::path::Path::new(path))?;
        Ok(RecycleIdentity {
            volume: entry.volume,
            file_id: entry.file_id,
            created: entry.metadata.creation_time(),
        })
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[cfg(windows)]
mod file_entry {
    include!("../../../cairn-shared/file_entry.rs");
}

#[cfg(all(test, windows))]
#[path = "../../../tests/cairn-desktop/os/recycle_identity/tests.rs"]
mod tests;
