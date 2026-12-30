// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Typed command lines for `CairnSetup.exe` and `CairnUninstall.exe`.
//!
//! A bare launch opens the window; the updater passes `/quiet /restart-app /expected-sha256
//! <hash>`. Any other token is refused instead of ignored: silently dropping a mistyped
//! `--expected-sha256` would turn a verified silent update into an unverified install.

const QUIET_FLAGS: [&str; 5] = ["--quiet", "/quiet", "-quiet", "/s", "-s"];
const RESTART_FLAGS: [&str; 3] = ["--restart-app", "/restart-app", "-restart-app"];
const RESTART_FLAG_NAME: &str = "--restart-app";
const SHA256_FLAGS: [&str; 3] = ["--expected-sha256", "/expected-sha256", "-expected-sha256"];
const SHA256_FLAG_NAME: &str = "--expected-sha256";
const SHA256_HEX_LENGTH: usize = 64;
const INSTALL_DIR_FLAG: &str = "--install-dir";
const PROGRAM_FILES_FLAG: &str = "--program-files";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupMode {
    /// Open the installation or removal window.
    Window,
    /// Run the unattended path used by the updater and by `QuietUninstallString`.
    Quiet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupArguments {
    pub mode: SetupMode,
    pub restart_app: bool,
    pub expected_sha256: Option<String>,
}

/// A parsed `CairnUninstall` command line. The uninstaller takes no update-specific flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UninstallArguments {
    pub mode: SetupMode,
}

/// A parsed `CairnInstallGuard` command line. Both folder arguments are mandatory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardArguments {
    pub install_dir: String,
    pub program_files: String,
}

/// Why a command line was refused. The binaries report these as a usage failure (exit code 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgumentError {
    Unknown(String),
    MissingValue(&'static str),
    MissingFlag(&'static str),
    InvalidValue { flag: &'static str, value: String },
    Duplicate(&'static str),
    UpdateFlagsRequireQuiet(&'static str),
}

impl std::fmt::Display for ArgumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(argument) => write!(f, "unknown argument `{argument}`"),
            Self::MissingValue(flag) => write!(f, "`{flag}` requires a value"),
            Self::MissingFlag(flag) => write!(f, "`{flag}` is required"),
            Self::InvalidValue { flag, value } => write!(
                f,
                "`{flag}` expects a {SHA256_HEX_LENGTH}-digit hexadecimal SHA-256, got `{value}`"
            ),
            Self::Duplicate(flag) => write!(f, "`{flag}` may only be given once"),
            Self::UpdateFlagsRequireQuiet(flag) => write!(f, "`{flag}` requires `--quiet`"),
        }
    }
}

impl std::error::Error for ArgumentError {}

/// Parses the `CairnSetup` command line. Flags and aliases are matched case-insensitively on
/// their ASCII spelling; values are matched exactly.
pub fn parse_setup_arguments(args: &[String]) -> Result<SetupArguments, ArgumentError> {
    let mut arguments = SetupArguments {
        mode: SetupMode::Window,
        restart_app: false,
        expected_sha256: None,
    };
    let mut index = 0;
    while let Some(raw) = args.get(index) {
        let flag = raw.to_ascii_lowercase();
        if QUIET_FLAGS.contains(&flag.as_str()) {
            arguments.mode = SetupMode::Quiet;
            index += 1;
        } else if RESTART_FLAGS.contains(&flag.as_str()) {
            arguments.restart_app = true;
            index += 1;
        } else if SHA256_FLAGS.contains(&flag.as_str()) {
            if arguments.expected_sha256.is_some() {
                return Err(ArgumentError::Duplicate(SHA256_FLAG_NAME));
            }
            let value = args
                .get(index + 1)
                .ok_or(ArgumentError::MissingValue(SHA256_FLAG_NAME))?;
            if value.starts_with(['-', '/']) {
                return Err(ArgumentError::MissingValue(SHA256_FLAG_NAME));
            }
            if !is_sha256(value) {
                return Err(ArgumentError::InvalidValue {
                    flag: SHA256_FLAG_NAME,
                    value: value.clone(),
                });
            }
            arguments.expected_sha256 = Some(value.clone());
            index += 2;
        } else {
            return Err(ArgumentError::Unknown(raw.clone()));
        }
    }
    if arguments.mode == SetupMode::Window {
        if arguments.restart_app {
            return Err(ArgumentError::UpdateFlagsRequireQuiet(RESTART_FLAG_NAME));
        }
        if arguments.expected_sha256.is_some() {
            return Err(ArgumentError::UpdateFlagsRequireQuiet(SHA256_FLAG_NAME));
        }
    }
    Ok(arguments)
}

/// Parses the `CairnUninstall` command line; only the quiet aliases are accepted.
pub fn parse_uninstall_arguments(args: &[String]) -> Result<UninstallArguments, ArgumentError> {
    let mut mode = SetupMode::Window;
    for raw in args {
        let flag = raw.to_ascii_lowercase();
        if QUIET_FLAGS.contains(&flag.as_str()) {
            mode = SetupMode::Quiet;
        } else {
            return Err(ArgumentError::Unknown(raw.clone()));
        }
    }
    Ok(UninstallArguments { mode })
}

/// Parses the `CairnInstallGuard` command line. Both paths are required, and any other token is
/// refused instead of ignored.
pub fn parse_guard_arguments(args: &[String]) -> Result<GuardArguments, ArgumentError> {
    let mut install_dir = None;
    let mut program_files = None;
    let mut index = 0;
    while let Some(raw) = args.get(index) {
        let (flag, slot) = match raw.to_ascii_lowercase().as_str() {
            INSTALL_DIR_FLAG => (INSTALL_DIR_FLAG, &mut install_dir),
            PROGRAM_FILES_FLAG => (PROGRAM_FILES_FLAG, &mut program_files),
            _ => return Err(ArgumentError::Unknown(raw.clone())),
        };
        if slot.is_some() {
            return Err(ArgumentError::Duplicate(flag));
        }
        let value = args
            .get(index + 1)
            .filter(|value| !value.is_empty() && !value.starts_with(['-', '/']))
            .ok_or(ArgumentError::MissingValue(flag))?;
        *slot = Some(value.clone());
        index += 2;
    }
    Ok(GuardArguments {
        install_dir: install_dir.ok_or(ArgumentError::MissingFlag(INSTALL_DIR_FLAG))?,
        program_files: program_files.ok_or(ArgumentError::MissingFlag(PROGRAM_FILES_FLAG))?,
    })
}

fn is_sha256(value: &str) -> bool {
    value.len() == SHA256_HEX_LENGTH && value.chars().all(|digit| digit.is_ascii_hexdigit())
}

#[cfg(test)]
#[path = "../../tests/cairn-setup/args/tests.rs"]
mod tests;
