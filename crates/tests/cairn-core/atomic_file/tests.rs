// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::StagedFile;
use std::io::Write as _;

#[test]
fn a_committed_stage_replaces_the_destination_and_keeps_no_temp() {
    let dir = tempfile::tempdir().expect("temp dir");
    let destination = dir.path().join("settings.toml");
    std::fs::write(&destination, "old").expect("seed destination");

    let (staged, mut file) = StagedFile::create(dir.path(), "settings.toml").expect("stage");
    file.write_all(b"new").expect("write stage");
    file.sync_all().expect("sync stage");
    drop(file);
    staged.commit(&destination).expect("commit stage");

    assert_eq!(
        std::fs::read_to_string(&destination).expect("read destination"),
        "new"
    );
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .expect("list dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        ["settings.toml"],
        "a committed stage leaves only the destination"
    );
}

#[test]
fn an_uncommitted_stage_removes_itself_and_spares_the_destination() {
    let dir = tempfile::tempdir().expect("temp dir");
    let destination = dir.path().join("CairnSetup.exe");
    std::fs::write(&destination, "installed").expect("seed destination");

    let (staged, mut file) = StagedFile::create(dir.path(), "CairnSetup.exe").expect("stage");
    file.write_all(b"partial download").expect("write stage");
    drop(file);
    drop(staged);

    assert_eq!(
        std::fs::read_to_string(&destination).expect("read destination"),
        "installed"
    );
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .expect("list dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        ["CairnSetup.exe"],
        "an abandoned stage removes its temp file"
    );
}
