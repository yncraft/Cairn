// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{PathProblem, validate_install_path_under};
use std::path::PathBuf;

#[test]
fn a_path_under_a_custom_root_is_accepted_case_insensitively() {
    let root = PathBuf::from(r"D:\Program Files");
    assert_eq!(
        validate_install_path_under(r"D:\PROGRAM FILES\Cairn\", &root),
        Ok(PathBuf::from(r"D:\PROGRAM FILES\Cairn"))
    );
}

#[test]
fn a_path_outside_the_supplied_root_is_rejected() {
    let root = PathBuf::from(r"D:\Program Files");
    assert_eq!(
        validate_install_path_under(r"C:\Program Files\Cairn", &root),
        Err(PathProblem::OutsideProgramFiles)
    );
    assert_eq!(
        validate_install_path_under(r"D:\Program Files", &root),
        Err(PathProblem::OutsideProgramFiles)
    );
}

#[test]
fn path_components_cannot_escape_or_carry_shell_metacharacters() {
    let root = PathBuf::from(r"C:\Program Files");
    for raw in [
        r"C:\Program Files\..\Windows",
        r"C:\Program Files\Cairn;C:\Tools",
        r"C:\Program Files\Cairn.",
        r"C:\Program Files\bad?name",
    ] {
        assert_eq!(
            validate_install_path_under(raw, &root),
            Err(PathProblem::Invalid),
            "{raw}"
        );
    }
}
