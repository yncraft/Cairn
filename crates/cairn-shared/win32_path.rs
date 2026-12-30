// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::path::Path;

pub(crate) const WIDE_PATH_INITIAL_CAPACITY: usize = 512;
pub(crate) const WIDE_PATH_MAX_CAPACITY: usize = 65536;
pub(crate) const WIDE_PATH_MAX_RETRIES: usize = 4;

pub(crate) fn normalized_dos_path(raw: &str) -> String {
    let lower = raw.replace('/', "\\").to_lowercase();
    if let Some(rest) = lower.strip_prefix(r"\\?\unc\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = lower.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        lower
    }
}

pub(crate) fn call_wide_path_api<F>(mut call: F) -> std::io::Result<Vec<u16>>
where
    F: FnMut(*mut u16, u32) -> u32,
{
    let mut buf = vec![0u16; WIDE_PATH_INITIAL_CAPACITY];
    for attempt in 0..=WIDE_PATH_MAX_RETRIES {
        let len = call(buf.as_mut_ptr(), buf.len() as u32) as usize;
        if len == 0 {
            return Err(std::io::Error::last_os_error());
        }
        if len < buf.len() {
            buf.truncate(len);
            return Ok(buf);
        }
        if len > WIDE_PATH_MAX_CAPACITY {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "wide path query returned a length above the supported capacity",
            ));
        }
        if attempt == WIDE_PATH_MAX_RETRIES {
            break;
        }
        buf.resize(len + 1, 0);
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "wide path query did not converge within the retry limit",
    ))
}

fn utf16_string(units: Vec<u16>) -> std::io::Result<String> {
    String::from_utf16(&units).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "path returned by Win32 is not valid UTF-16",
        )
    })
}

pub(crate) fn expand_long_dos_path(path: &Path) -> std::io::Result<String> {
    use windows_sys::Win32::Storage::FileSystem::{GetFullPathNameW, GetLongPathNameW};

    let raw_wide = crate::win32_wide::to_wide_path_nul_checked(path).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "path contains an embedded NUL",
        )
    })?;
    // SAFETY: `raw_wide` is NUL-terminated and the buffer passed to the closure is writable
    // for its full length.
    let full_units = call_wide_path_api(|buf_ptr, buf_len| unsafe {
        GetFullPathNameW(raw_wide.as_ptr(), buf_len, buf_ptr, std::ptr::null_mut())
    })?;
    let full_wide = crate::win32_wide::to_wide_nul(&utf16_string(full_units)?);
    // SAFETY: `full_wide` is NUL-terminated and the buffer passed to the closure is writable
    // for its full length.
    let long_units = call_wide_path_api(|buf_ptr, buf_len| unsafe {
        GetLongPathNameW(full_wide.as_ptr(), buf_ptr, buf_len)
    })?;

    Ok(normalized_dos_path(&utf16_string(long_units)?))
}

#[cfg(test)]
#[path = "../tests/cairn-shared/win32_path/tests.rs"]
mod tests;
