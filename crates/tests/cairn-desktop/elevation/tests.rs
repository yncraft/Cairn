// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn a_locked_installer_must_still_match_its_hash() {
    let temp = tempfile::tempdir().expect("temp dir");
    let installer = temp.path().join("CairnSetup.exe");
    std::fs::write(&installer, b"abc").expect("installer");
    let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let file = lock_verified_installer(&installer, known).expect("matching hash");
    drop(file);
    assert!(matches!(
        lock_verified_installer(&installer, &"0".repeat(64)),
        Err(InstallerLockError::HashMismatch)
    ));
    assert!(matches!(
        lock_verified_installer(&temp.path().join("missing.exe"), known),
        Err(InstallerLockError::NotFound)
    ));
}
