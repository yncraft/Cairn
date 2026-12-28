// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::path::Path;
use windows_sys::Win32::Foundation::{
    ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_ID_INFO, FileIdInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
};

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

fn file_id(file: &File) -> io::Result<(u64, u128)> {
    let handle = file.as_raw_handle();
    let mut info = FILE_ID_INFO::default();
    // SAFETY: file owns the live handle and the output size matches FileIdInfo.
    if unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    } != 0
    {
        return Ok((
            info.VolumeSerialNumber,
            u128::from_le_bytes(info.FileId.Identifier),
        ));
    }
    let error = io::Error::last_os_error();
    if !file_id_unsupported(&error) {
        return Err(error);
    }
    let mut legacy = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: FAT and exFAT may only support the legacy query on this same handle.
    if unsafe { GetFileInformationByHandle(handle, &mut legacy) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(from_by_handle_info(&legacy))
}

fn file_id_unsupported(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error().map(|code| code as u32),
        Some(ERROR_INVALID_FUNCTION | ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED)
    )
}

fn from_by_handle_info(info: &BY_HANDLE_FILE_INFORMATION) -> (u64, u128) {
    (
        u64::from(info.dwVolumeSerialNumber),
        (u128::from(info.nFileIndexHigh) << 32) | u128::from(info.nFileIndexLow),
    )
}
