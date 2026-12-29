// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs::{Metadata, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
};

include!("file_id.rs");

pub struct FileEntry {
    pub metadata: Metadata,
    pub volume: u64,
    pub file_id: u128,
}

pub fn read_entry(path: &Path) -> io::Result<FileEntry> {
    let file = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let (volume, file_id) = file_id(&file)?;
    Ok(FileEntry {
        metadata: file.metadata()?,
        volume,
        file_id,
    })
}
