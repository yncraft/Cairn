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
mod tests {
    use super::*;

    #[test]
    fn recycle_identity_matches_short_and_long_unicode_paths() {
        let root = tempfile::tempdir().unwrap();
        let mut dir = root.path().to_path_buf();
        let short = root.path().join("报告.txt");
        std::fs::write(&short, b"recycle-check").unwrap();
        let id = recycle_identity(short.to_str().unwrap()).unwrap();
        for segment in 0..12 {
            dir.push(format!("资料归档_{segment}_0123456789abcdef"));
        }
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("报告.txt");
        let path = file.to_str().unwrap();
        assert!(path.encode_utf16().count() >= 260);
        std::fs::rename(&short, &file).unwrap();
        assert_eq!(recycle_identity(path).unwrap(), id);
        assert_ne!(id.file_id, 0);
        assert_ne!(id.created, 0);
    }
}
