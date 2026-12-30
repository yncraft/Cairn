// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn test_path_cache_reconstruction() {
    let mut arena = NamePool::default();
    let (root_name_off, root_name_len, _) = arena.insert("");
    let (win_off, win_len, _) = arena.insert("Windows");
    let (sys_off, sys_len, _) = arena.insert("System32");
    let (cmd_off, cmd_len, cmd_ext) = arena.insert("cmd.exe");

    let records = vec![
        FileRecord {
            frn: 5,
            parent_idx: FileRecord::ROOT_PARENT,
            name_offset: root_name_off,
            name_len: root_name_len,
            ext_offset: u16::MAX,
            volume_id: 0,
            flags: crate::model::FLAG_DIRECTORY,
            size: 0,
            modified_ts: 0,
            created_ts: 0,
        },
        FileRecord {
            frn: 100,
            parent_idx: 0,
            name_offset: win_off,
            name_len: win_len,
            ext_offset: u16::MAX,
            volume_id: 0,
            flags: crate::model::FLAG_DIRECTORY,
            size: 0,
            modified_ts: 0,
            created_ts: 0,
        },
        FileRecord {
            frn: 101,
            parent_idx: 1,
            name_offset: sys_off,
            name_len: sys_len,
            ext_offset: u16::MAX,
            volume_id: 0,
            flags: crate::model::FLAG_DIRECTORY,
            size: 0,
            modified_ts: 0,
            created_ts: 0,
        },
        FileRecord {
            frn: 102,
            parent_idx: 2,
            name_offset: cmd_off,
            name_len: cmd_len,
            ext_offset: cmd_ext,
            volume_id: 0,
            flags: 0,
            size: 300000,
            modified_ts: 0,
            created_ts: 0,
        },
    ];

    let cache = DirectoryPathCache::new();
    let full = cache.get_full_path(&records, &arena, 'C', 3);
    assert_eq!(full, "C:\\Windows\\System32\\cmd.exe");

    let root = root_path_for_drive('C');
    let parent = cache.get_parent_path_with_root(&records, &arena, &root, 3);
    assert_eq!(&*parent, "C:\\Windows\\System32\\");
    assert!(cache.allocated_bytes() > 0);
}

#[test]
fn cache_eviction_preserves_most_entries_through_path_lookups() {
    let cache = DirectoryPathCache::new();
    let mut arena = NamePool::default();
    let mut records = Vec::with_capacity(MAX_DIRECTORY_CACHE_ENTRIES * 2 + 2);
    let (root_off, root_len, root_ext) = arena.insert("");
    records.push(FileRecord {
        frn: 1,
        parent_idx: FileRecord::ROOT_PARENT,
        name_offset: root_off,
        name_len: root_len,
        ext_offset: root_ext,
        volume_id: 0,
        flags: crate::model::FLAG_DIRECTORY,
        size: 0,
        modified_ts: 0,
        created_ts: 0,
    });

    for i in 0..=MAX_DIRECTORY_CACHE_ENTRIES {
        let (off, len, ext) = arena.insert(&format!("dir_{i}"));
        records.push(FileRecord {
            frn: 10 + i as u64,
            parent_idx: 0,
            name_offset: off,
            name_len: len,
            ext_offset: ext,
            volume_id: 0,
            flags: crate::model::FLAG_DIRECTORY,
            size: 0,
            modified_ts: 0,
            created_ts: 0,
        });
    }
    for i in 0..=MAX_DIRECTORY_CACHE_ENTRIES {
        let (off, len, ext) = arena.insert("file.txt");
        records.push(FileRecord {
            frn: 20_000 + i as u64,
            parent_idx: 1 + i as u32,
            name_offset: off,
            name_len: len,
            ext_offset: ext,
            volume_id: 0,
            flags: 0,
            size: 0,
            modified_ts: 0,
            created_ts: 0,
        });
    }

    let root = root_path_for_drive('C');
    for i in 0..MAX_DIRECTORY_CACHE_ENTRIES {
        let path = cache.get_parent_path_with_root(
            &records,
            &arena,
            &root,
            (MAX_DIRECTORY_CACHE_ENTRIES + 2 + i) as u32,
        );
        assert_eq!(&*path, format!("C:\\dir_{i}\\"));
    }

    let path = cache.get_parent_path_with_root(
        &records,
        &arena,
        &root,
        (MAX_DIRECTORY_CACHE_ENTRIES * 2 + 2) as u32,
    );
    assert_eq!(&*path, format!("C:\\dir_{MAX_DIRECTORY_CACHE_ENTRIES}\\"));
    let cached = cache.entry_count();
    assert!(cached > MAX_DIRECTORY_CACHE_ENTRIES * 7 / 10);
    assert!(cached <= MAX_DIRECTORY_CACHE_ENTRIES);
}

#[test]
fn canonical_path_resolves_dot_segments_and_missing_leaf() {
    let base = std::env::temp_dir().join(format!("cairn-canonical-{}", std::process::id()));
    let leaf_dir = base.join("leaf-dir");
    std::fs::create_dir_all(&leaf_dir).expect("create leaf dir");
    let messy = leaf_dir
        .join("..")
        .join("leaf-dir")
        .join(".")
        .join("leaf.txt");
    let direct = leaf_dir.join("leaf.txt");
    assert_eq!(canonical_path(&messy), canonical_path(&direct));
    let missing_middle = leaf_dir.join("no-such-dir").join("file.txt");
    assert_eq!(
        canonical_path(&missing_middle),
        strip_long_path_prefix(&std::fs::canonicalize(&leaf_dir).expect("leaf dir canonicalizes"))
            .join("no-such-dir")
            .join("file.txt")
    );
    assert_eq!(
        canonical_path(std::path::Path::new("a/./b/../c")),
        std::path::PathBuf::from("a").join("c")
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn long_path_prefixes_strip_to_plain_drive_and_unc_forms() {
    assert_eq!(
        strip_long_path_prefix(std::path::Path::new(r"\\?\C:\Users\test")),
        PathBuf::from(r"C:\Users\test")
    );
    assert_eq!(
        strip_long_path_prefix(std::path::Path::new(r"\\?\UNC\server\share\dir")),
        PathBuf::from(r"\\server\share\dir")
    );
    assert_eq!(
        strip_long_path_prefix(std::path::Path::new(r"C:\Users\test")),
        PathBuf::from(r"C:\Users\test")
    );
}

#[test]
fn canonical_path_preserves_leading_parent_segments_of_relative_paths() {
    assert_eq!(
        canonical_path(std::path::Path::new("../a")),
        PathBuf::from("..").join("a")
    );
    assert_eq!(
        canonical_path(std::path::Path::new("a/../../b")),
        PathBuf::from("..").join("b")
    );
}

#[cfg(windows)]
#[test]
fn canonical_path_keeps_drive_relative_and_root_parent_segments() {
    assert_eq!(
        canonical_path(std::path::Path::new(r"C:..\a")),
        PathBuf::from(r"C:..\a")
    );
    assert_eq!(
        canonical_path(std::path::Path::new(r"C:a\..\..\b")),
        PathBuf::from(r"C:..\b")
    );
    assert_eq!(
        canonical_path(std::path::Path::new(r"C:\..\a")),
        PathBuf::from(r"C:\a")
    );
}

#[cfg(windows)]
#[test]
fn lexical_normalize_keeps_the_unc_share_root() {
    assert_eq!(
        lexical_normalize_path(std::path::Path::new(r"\\server\share\..\a")),
        PathBuf::from(r"\\server\share\a")
    );
    assert_eq!(
        lexical_normalize_path(std::path::Path::new(r"\\server\share\a\..\..\b")),
        PathBuf::from(r"\\server\share\b")
    );
}

#[cfg(windows)]
#[test]
fn canonical_paths_pin_dangling_leaf_and_junction_parent_semantics() {
    let base =
        std::env::temp_dir().join(format!("cairn-canonical-junction-{}", std::process::id()));
    let real = base.join("real");
    let deep = base.join("other").join("deep");
    std::fs::create_dir_all(&real).expect("create real dir");
    std::fs::create_dir_all(&deep).expect("create deep dir");
    let dir_link = base.join("link");
    let real_link = base.join("real-link");
    let dangling = real.join("dangling.txt");
    let links_ready = std::os::windows::fs::symlink_dir(&deep, &dir_link)
        .and_then(|()| std::os::windows::fs::symlink_dir(&real, &real_link))
        .and_then(|()| {
            std::os::windows::fs::symlink_file(real.join("missing-target.txt"), &dangling)
        });
    if let Err(error) = links_ready {
        let ci = std::env::var("CI")
            .map(|value| {
                let trimmed = value.trim();
                !trimmed.is_empty() && trimmed != "false" && trimmed != "0"
            })
            .unwrap_or(false);
        if ci {
            panic!("symlink creation failed in CI: {error}");
        }
        eprintln!("skipping dangling leaf test: {error}");
        let _ = std::fs::remove_dir_all(&base);
        return;
    }
    let real_canonical =
        strip_long_path_prefix(&std::fs::canonicalize(&real).expect("real dir canonicalizes"));
    let through_real_link = real_link.join("dangling.txt");
    assert_eq!(
        canonical_parent_path(&through_real_link),
        real_canonical.join("dangling.txt")
    );
    assert_eq!(
        canonical_path(&through_real_link),
        real_canonical.join("dangling.txt")
    );
    assert_eq!(
        canonical_path(&real_link.join("no-such-dir").join("file.txt")),
        real_canonical.join("no-such-dir").join("file.txt")
    );
    let through_junction = dir_link.join("..").join("missing.txt");
    let base_canonical =
        strip_long_path_prefix(&std::fs::canonicalize(&base).expect("base dir canonicalizes"));
    assert_eq!(
        canonical_path(&through_junction),
        base_canonical.join("missing.txt")
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(windows)]
#[test]
fn canonical_parent_path_keeps_a_symlink_leaf_name() {
    let base = std::env::temp_dir().join(format!("cairn-parent-{}", std::process::id()));
    let real = base.join("real");
    let dir_link = base.join("link");
    std::fs::create_dir_all(&real).expect("create real dir");
    std::fs::write(real.join("target.txt"), "x").expect("write target");
    let leaf_link = real.join("link.txt");
    let links_ready = std::os::windows::fs::symlink_dir(&real, &dir_link)
        .and_then(|()| std::os::windows::fs::symlink_file(real.join("target.txt"), &leaf_link))
        .is_ok();
    if !links_ready {
        let ci = std::env::var("CI")
            .map(|value| {
                let trimmed = value.trim();
                !trimmed.is_empty() && trimmed != "false" && trimmed != "0"
            })
            .unwrap_or(false);
        if ci {
            panic!("symlink creation failed in CI; cannot verify leaf preservation");
        }
        eprintln!("skipping leaf symlink test: symlink creation unavailable");
        let _ = std::fs::remove_dir_all(&base);
        return;
    }
    assert_eq!(
        canonical_parent_path(&dir_link.join("link.txt")),
        canonical_path(&real).join("link.txt")
    );
    assert_eq!(
        canonical_path(&dir_link.join("link.txt")),
        canonical_path(&real.join("target.txt"))
    );
    let _ = std::fs::remove_dir_all(&base);
}
#[test]
fn poisoned_cache_recovers_by_clearing() {
    let cache = Arc::new(DirectoryPathCache::new());
    cache.write_guard().insert(1, Arc::from("C:\\sentinel\\"));
    let writer = Arc::clone(&cache);
    let joined = std::thread::spawn(move || {
        let _guard = writer.write_guard();
        panic!("poison the cache lock");
    })
    .join();
    let panic_payload = joined.expect_err("writer thread must have panicked");
    assert!(
        panic_payload.downcast_ref::<&str>().is_some()
            || panic_payload.downcast_ref::<String>().is_some(),
        "writer thread payload must carry the panic message"
    );
    assert_eq!(
        cache.entry_count(),
        0,
        "poison recovery clears stale entries"
    );
    cache.write_guard().insert(7, Arc::from("C:\\data\\"));
    assert_eq!(cache.entry_count(), 1, "cache stays usable after recovery");
}
