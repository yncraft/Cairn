// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Path reconstruction and directory path memoization cache.
//!
//! Paths move through the system as lossy strings: `strip_long_path_prefix` converts
//! through `to_string_lossy`, so a segment that cannot round-trip through lossy UTF-8
//! conversion is replaced rather than preserved. A lossless path encoding would need
//! an end-to-end `OsStr` rewrite and is deliberately out of scope here.

use crate::arena::NamePool;
use crate::model::FileRecord;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

const MAX_DIRECTORY_CACHE_ENTRIES: usize = 16_384;

pub(crate) const MAX_PATH_DEPTH: usize = 256;

static ROOT_PATHS: std::sync::LazyLock<[Arc<str>; 26]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let letter = (b'A' + i as u8) as char;
        Arc::from(format!("{letter}:\\"))
    })
});

/// Returns a pre-allocated static `Arc<str>` for standard root drive paths (e.g. `C:\`), avoiding heap allocation.
#[inline]
pub fn root_path_for_drive(drive_letter: char) -> Arc<str> {
    let upper = drive_letter.to_ascii_uppercase();
    if upper.is_ascii_uppercase() {
        let idx = (upper as u8 - b'A') as usize;
        ROOT_PATHS[idx].clone()
    } else {
        Arc::from(format!("{upper}:\\"))
    }
}

/// Extracts the uppercase ASCII drive letter from a path beginning with `X:` (e.g. `C:\...` or `C:`).
#[inline]
pub fn drive_letter_prefix(path: &str) -> Option<char> {
    let bytes = path.as_bytes();
    (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        .then(|| (bytes[0] as char).to_ascii_uppercase())
}

pub fn canonical_path(path: &Path) -> PathBuf {
    if path.is_relative() {
        return lexical_normalize_path(path);
    }
    enum Suffix {
        Normal(std::ffi::OsString),
        ParentDir,
    }
    let mut suffix: Vec<Suffix> = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(resolved) = std::fs::canonicalize(&current) {
            let mut out = strip_long_path_prefix(&resolved);
            for part in suffix.iter().rev() {
                match part {
                    Suffix::Normal(name) => out.push(name),
                    Suffix::ParentDir => {
                        out.pop();
                    }
                }
            }
            return out;
        }
        match current.components().next_back() {
            Some(Component::Normal(name)) => {
                suffix.push(Suffix::Normal(name.to_os_string()));
            }
            Some(Component::ParentDir) => suffix.push(Suffix::ParentDir),
            Some(Component::CurDir) => {}
            _ => return lexical_normalize_path(path),
        }
        if !current.pop() {
            return lexical_normalize_path(path);
        }
    }
}

pub fn lexical_normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir) => {}
                Some(Component::Prefix(_)) => out.push(".."),
                _ => out.push(".."),
            },
            Component::Normal(part) => out.push(part),
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

fn strip_long_path_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    PathBuf::from(strip_device_prefix(&text).to_string())
}

pub fn canonical_existing_path(path: &Path) -> std::io::Result<PathBuf> {
    Ok(strip_long_path_prefix(&std::fs::canonicalize(path)?))
}

pub fn canonical_parent_path(path: &Path) -> PathBuf {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => canonical_path(parent).join(name),
        _ => canonical_path(path),
    }
}

#[inline]
pub(crate) fn is_device_path(path: &str) -> bool {
    path.starts_with(r"\\?\") || path.starts_with(r"\\.\")
}

#[inline]
pub(crate) fn strip_device_prefix(path: &str) -> &str {
    path.strip_prefix(r"\\?\")
        .or_else(|| path.strip_prefix(r"\\.\"))
        .unwrap_or(path)
}

/// Extracts the uppercase ASCII drive letter from an exact mount root (`X:\` or `X:/`).
#[inline]
pub fn drive_letter_of_mount(path: &str) -> Option<char> {
    if path.len() == 3 && matches!(path.as_bytes()[2], b'\\' | b'/') {
        drive_letter_prefix(path)
    } else {
        None
    }
}

/// Normalizes an index source root (drive letter `C:\`, mount point `C:\Mounts\Data`, or folder
/// `D:\Projects`) into an `Arc<str>` ending with `\` while reusing static drive roots when matched.
pub fn normalize_root(root_prefix: &str) -> Arc<str> {
    let trimmed = root_prefix.trim();
    if let Some(drive) = drive_letter_prefix(trimmed)
        && trimmed.as_bytes()[2..]
            .iter()
            .all(|ch| *ch == b'\\' || *ch == b'/')
    {
        return root_path_for_drive(drive);
    }
    if trimmed.is_empty() {
        return Arc::from("");
    }
    let mut normalized = trimmed.replace('/', "\\");
    if !normalized.ends_with('\\') {
        normalized.push('\\');
    }
    Arc::from(normalized.as_str())
}

/// Thread-safe directory path cache mapping directory indices to cached directory paths.
#[derive(Default)]
pub struct DirectoryPathCache {
    cache: RwLock<HashMap<u32, Arc<str>>>,
}

fn read_cache_recovered(
    cache: &RwLock<HashMap<u32, Arc<str>>>,
) -> RwLockReadGuard<'_, HashMap<u32, Arc<str>>> {
    loop {
        match cache.read() {
            Ok(guard) => return guard,
            Err(poison) => {
                drop(poison);
                drop(write_cache_recovered(cache));
            }
        }
    }
}

fn write_cache_recovered(
    cache: &RwLock<HashMap<u32, Arc<str>>>,
) -> RwLockWriteGuard<'_, HashMap<u32, Arc<str>>> {
    match cache.write() {
        Ok(guard) => guard,
        Err(poison) => {
            let mut guard = poison.into_inner();
            guard.clear();
            guard.shrink_to_fit();
            cache.clear_poison();
            guard
        }
    }
}

impl DirectoryPathCache {
    pub fn new() -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
        }
    }

    fn read_guard(&self) -> RwLockReadGuard<'_, HashMap<u32, Arc<str>>> {
        read_cache_recovered(&self.cache)
    }

    fn write_guard(&self) -> RwLockWriteGuard<'_, HashMap<u32, Arc<str>>> {
        write_cache_recovered(&self.cache)
    }

    /// Clears the path cache (e.g. after USN rename or directory moves) and frees memory.
    pub fn clear(&self) {
        let mut lock = self.write_guard();
        lock.clear();
        lock.shrink_to_fit();
    }

    /// Returns estimated heap bytes held by the map table and cached `Arc<str>` payloads.
    pub fn allocated_bytes(&self) -> usize {
        let lock = self.read_guard();
        let table = crate::frn_index::hashmap_table_bytes::<u32, Arc<str>>(lock.capacity());
        let strings: usize = lock
            .values()
            .map(|s| 2 * size_of::<usize>() + s.len())
            .sum();
        table + strings
    }

    pub fn entry_count(&self) -> usize {
        self.read_guard().len()
    }

    /// Reconstructs the parent directory path using a pre-normalized `Arc<str>` root ending in `\`.
    pub fn get_parent_path_with_root(
        &self,
        records: &[FileRecord],
        arena: &NamePool,
        root: &Arc<str>,
        record_idx: u32,
    ) -> Arc<str> {
        let parent_idx = match records.get(record_idx as usize) {
            Some(rec) => rec.parent_idx,
            None => return root.clone(),
        };

        if parent_idx == FileRecord::ROOT_PARENT || parent_idx == record_idx {
            return root.clone();
        }

        {
            let read_guard = self.read_guard();
            if let Some(cached) = read_guard.get(&parent_idx) {
                return cached.clone();
            }
        }

        let (computed_path, intermediates) =
            reconstruct_dir_path(records, arena, root, parent_idx, &self.cache);

        {
            let mut write_guard = self.write_guard();
            if write_guard.len() >= MAX_DIRECTORY_CACHE_ENTRIES {
                let to_remove = MAX_DIRECTORY_CACHE_ENTRIES / 4;
                let keys: Vec<u32> = write_guard.keys().take(to_remove).copied().collect();
                for k in keys {
                    write_guard.remove(&k);
                }
            }
            for (idx, path) in intermediates {
                write_guard.insert(idx, path);
            }
            write_guard.insert(parent_idx, computed_path.clone());
        }

        computed_path
    }

    /// Reconstructs the complete path (including file name) for `record_idx` using a drive letter.
    pub fn get_full_path(
        &self,
        records: &[FileRecord],
        arena: &NamePool,
        drive_letter: char,
        record_idx: u32,
    ) -> String {
        let root = root_path_for_drive(drive_letter);
        self.get_full_path_with_root(records, arena, &root, record_idx)
    }

    /// Reconstructs the complete path using a pre-normalized `Arc<str>` root.
    pub fn get_full_path_with_root(
        &self,
        records: &[FileRecord],
        arena: &NamePool,
        root: &Arc<str>,
        record_idx: u32,
    ) -> String {
        let mut path = String::new();
        self.write_full_path_with_root(records, arena, root, record_idx, &mut path);
        path
    }

    pub fn write_full_path_with_root(
        &self,
        records: &[FileRecord],
        arena: &NamePool,
        root: &Arc<str>,
        record_idx: u32,
        path: &mut String,
    ) {
        path.clear();
        let Some(rec) = records.get(record_idx as usize) else {
            return;
        };

        let parent_path = self.get_parent_path_with_root(records, arena, root, record_idx);
        path.push_str(&parent_path);
        if !parent_path.ends_with('\\') {
            path.push('\\');
        }
        path.push_str(arena.get_name(rec.name_offset, rec.name_len));
    }
}

fn reconstruct_dir_path(
    records: &[FileRecord],
    arena: &NamePool,
    root: &str,
    dir_idx: u32,
    cache: &RwLock<HashMap<u32, Arc<str>>>,
) -> (Arc<str>, Vec<(u32, Arc<str>)>) {
    let mut chain = Vec::new();
    let mut curr_idx = dir_idx;
    let mut visited = 0;
    let mut cached_prefix = None;

    {
        let read_guard = read_cache_recovered(cache);
        while curr_idx != FileRecord::ROOT_PARENT && visited < MAX_PATH_DEPTH {
            visited += 1;
            let Some(rec) = records.get(curr_idx as usize) else {
                break;
            };

            let name = arena.get_name(rec.name_offset, rec.name_len);
            if !name.is_empty() {
                chain.push((curr_idx, name));
            }

            if rec.parent_idx == curr_idx || rec.parent_idx == FileRecord::ROOT_PARENT {
                break;
            }

            if let Some(prefix) = read_guard.get(&rec.parent_idx) {
                cached_prefix = Some(prefix.clone());
                break;
            }

            curr_idx = rec.parent_idx;
        }
    }

    let mut current_path = if let Some(prefix) = cached_prefix {
        let mut s = String::with_capacity(prefix.len() + chain.len() * 16);
        s.push_str(&prefix);
        s
    } else {
        let mut s = String::with_capacity(root.len() + chain.len() * 16);
        s.push_str(root);
        if !root.is_empty() && !root.ends_with('\\') {
            s.push('\\');
        }
        s
    };

    let mut intermediates = Vec::new();
    let chain_len = chain.len();

    for (i, &(node_idx, seg)) in chain.iter().rev().enumerate() {
        current_path.push_str(seg);
        current_path.push('\\');
        if i + 1 < chain_len {
            intermediates.push((node_idx, Arc::from(current_path.as_str())));
        }
    }

    (Arc::from(current_path.as_str()), intermediates)
}

#[cfg(test)]
#[path = "../../tests/cairn-core/path_cache/tests.rs"]
mod tests;
