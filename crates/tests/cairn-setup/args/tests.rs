// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{
    ArgumentError, SetupArguments, SetupMode, parse_guard_arguments, parse_setup_arguments,
    parse_uninstall_arguments,
};

fn argv(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn sha256(fill: char) -> String {
    std::iter::repeat_n(fill, 64).collect()
}

#[test]
fn every_documented_alias_selects_its_effect() {
    for quiet in ["--quiet", "/quiet", "-quiet", "/s", "-s", "--QUIET", "/S"] {
        let parsed = parse_setup_arguments(&argv(&[quiet])).expect("quiet alias");
        assert_eq!(parsed.mode, SetupMode::Quiet, "{quiet}");
        assert!(!parsed.restart_app, "{quiet}");
        assert_eq!(parsed.expected_sha256, None, "{quiet}");
    }
    for restart in [
        "--restart-app",
        "/restart-app",
        "-restart-app",
        "--RESTART-APP",
    ] {
        let parsed = parse_setup_arguments(&argv(&[restart, "/quiet"])).expect("restart alias");
        assert_eq!(parsed.mode, SetupMode::Quiet, "{restart}");
        assert!(parsed.restart_app, "{restart}");
    }
    for sha_flag in ["--expected-sha256", "/expected-sha256", "-expected-sha256"] {
        let digest = sha256('a');
        let parsed = parse_setup_arguments(&argv(&[sha_flag, digest.as_str(), "/quiet"]))
            .expect("sha alias");
        assert_eq!(parsed.expected_sha256.as_deref(), Some(digest.as_str()));
    }
}

#[test]
fn the_updater_command_line_parses_as_one_quiet_verified_update() {
    let digest = sha256('b');
    let parsed = parse_setup_arguments(&argv(&[
        "/quiet",
        "/restart-app",
        "/expected-sha256",
        digest.as_str(),
    ]))
    .expect("updater command line");
    assert_eq!(
        parsed,
        SetupArguments {
            mode: SetupMode::Quiet,
            restart_app: true,
            expected_sha256: Some(digest),
        }
    );
}

#[test]
fn an_empty_command_line_opens_the_window() {
    let parsed = parse_setup_arguments(&[]).expect("bare launch");
    assert_eq!(parsed.mode, SetupMode::Window);
    assert!(!parsed.restart_app);
    assert_eq!(parsed.expected_sha256, None);

    let uninstall = parse_uninstall_arguments(&[]).expect("bare uninstall");
    assert_eq!(uninstall.mode, SetupMode::Window);
}

#[test]
fn update_flags_without_quiet_are_refused() {
    assert_eq!(
        parse_setup_arguments(&argv(&["/restart-app"])),
        Err(ArgumentError::UpdateFlagsRequireQuiet("--restart-app"))
    );
    let digest = sha256('e');
    assert_eq!(
        parse_setup_arguments(&argv(&["/expected-sha256", digest.as_str()])),
        Err(ArgumentError::UpdateFlagsRequireQuiet("--expected-sha256"))
    );
    let bare = parse_setup_arguments(&argv(&["/restart-app", "/quiet", digest.as_str()]))
        .expect_err("a bare digest is still an unknown argument");
    assert!(matches!(bare, ArgumentError::Unknown(_)));
    assert!(
        parse_setup_arguments(&argv(&[
            "/restart-app",
            "/quiet",
            "/expected-sha256",
            digest.as_str()
        ]))
        .is_ok()
    );
}

#[test]
fn unknown_arguments_are_refused_instead_of_ignored() {
    assert_eq!(
        parse_setup_arguments(&argv(&["--bogus"])),
        Err(ArgumentError::Unknown("--bogus".to_string()))
    );
    assert_eq!(
        parse_setup_arguments(&argv(&["/quiet", "trailing"])),
        Err(ArgumentError::Unknown("trailing".to_string()))
    );
    assert_eq!(
        parse_uninstall_arguments(&argv(&["--restart-app"])),
        Err(ArgumentError::Unknown("--restart-app".to_string()))
    );
}

#[test]
fn a_sha_flag_without_a_usable_value_is_refused() {
    assert_eq!(
        parse_setup_arguments(&argv(&["/expected-sha256"])),
        Err(ArgumentError::MissingValue("--expected-sha256"))
    );
    assert_eq!(
        parse_setup_arguments(&argv(&["/expected-sha256", "/quiet"])),
        Err(ArgumentError::MissingValue("--expected-sha256"))
    );

    for value in [
        "abc123",
        "",
        "z".repeat(64).as_str(),
        "A".repeat(63).as_str(),
    ] {
        assert_eq!(
            parse_setup_arguments(&argv(&["/expected-sha256", value])),
            Err(ArgumentError::InvalidValue {
                flag: "--expected-sha256",
                value: value.to_string(),
            }),
            "{value:?}"
        );
    }

    assert_eq!(
        parse_setup_arguments(&argv(&[
            "/expected-sha256",
            sha256('c').as_str(),
            "/expected-sha256",
            sha256('d').as_str(),
        ])),
        Err(ArgumentError::Duplicate("--expected-sha256"))
    );
}

#[test]
fn the_uninstaller_accepts_only_quiet_aliases() {
    for quiet in ["--quiet", "/quiet", "-quiet", "/s", "-s"] {
        let parsed = parse_uninstall_arguments(&argv(&[quiet])).expect("quiet alias");
        assert_eq!(parsed.mode, SetupMode::Quiet, "{quiet}");
    }
}

#[test]
fn the_install_guard_requires_both_paths_in_any_order() {
    let parsed = parse_guard_arguments(&argv(&[
        "--program-files",
        r"C:\Program Files",
        "--install-dir",
        r"C:\Program Files\Cairn\",
    ]))
    .expect("the MSI command line");
    assert_eq!(parsed.install_dir, r"C:\Program Files\Cairn\");
    assert_eq!(parsed.program_files, r"C:\Program Files");

    let flipped = parse_guard_arguments(&argv(&[
        "--INSTALL-DIR",
        r"C:\Program Files\Cairn",
        "--PROGRAM-FILES",
        r"C:\Program Files",
    ]))
    .expect("flag names are case-insensitive");
    assert_eq!(flipped.install_dir, r"C:\Program Files\Cairn");
}

#[test]
fn the_install_guard_fails_closed_on_unknown_missing_and_duplicate_flags() {
    assert_eq!(
        parse_guard_arguments(&argv(&["--install-dir", r"C:\Program Files\Cairn"])),
        Err(ArgumentError::MissingFlag("--program-files"))
    );
    assert_eq!(
        parse_guard_arguments(&argv(&["--program-files", r"C:\Program Files"])),
        Err(ArgumentError::MissingFlag("--install-dir"))
    );
    assert_eq!(
        parse_guard_arguments(&argv(&[
            "--install-dir",
            r"C:\Program Files\Cairn",
            "--program-files",
            r"C:\Program Files",
            "--force",
        ])),
        Err(ArgumentError::Unknown("--force".to_string()))
    );
    assert_eq!(
        parse_guard_arguments(&argv(&["--install-dir"])),
        Err(ArgumentError::MissingValue("--install-dir"))
    );
    assert_eq!(
        parse_guard_arguments(&argv(&[
            "--install-dir",
            "",
            "--program-files",
            r"C:\Program Files",
        ])),
        Err(ArgumentError::MissingValue("--install-dir"))
    );
    assert_eq!(
        parse_guard_arguments(&argv(&[
            "--install-dir",
            r"C:\Program Files\Cairn",
            "--install-dir",
            r"C:\Program Files\Other",
        ])),
        Err(ArgumentError::Duplicate("--install-dir"))
    );
    assert_eq!(
        parse_guard_arguments(&argv(&[
            "C:\\Program Files\\Cairn",
            "--program-files",
            r"C:\Program Files",
        ])),
        Err(ArgumentError::Unknown(
            r"C:\Program Files\Cairn".to_string()
        ))
    );
}
