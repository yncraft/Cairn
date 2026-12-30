// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

#![forbid(unsafe_code)]

//! Filename validation for in-place renames.

pub const MAX_NAME_UTF16_UNITS: usize = 255;

const INVALID_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

const RESERVED_STEMS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenameError {
    Empty,
    Unchanged,
    InvalidChar(char),
    TrailingDotOrSpace,
    ReservedName,
    TooLong,
    TargetExists,
    Cancelled,
    Shell { message: String },
}

impl RenameError {
    pub fn message_key(&self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("rename_error_empty"),
            Self::Unchanged => Some("rename_error_unchanged"),
            Self::InvalidChar(_) => Some("rename_error_invalid_char"),
            Self::TrailingDotOrSpace => Some("rename_error_trailing_dot_or_space"),
            Self::ReservedName => Some("rename_error_reserved"),
            Self::TooLong => Some("rename_error_too_long"),
            Self::TargetExists => Some("rename_error_target_exists"),
            Self::Cancelled | Self::Shell { .. } => None,
        }
    }
}

/// Validates one Windows filename component and returns it as typed.
pub fn validate_name(current: &str, proposed: &str) -> Result<String, RenameError> {
    if proposed.chars().all(char::is_whitespace) {
        return Err(RenameError::Empty);
    }
    if proposed == current {
        return Err(RenameError::Unchanged);
    }
    if let Some(invalid) = proposed
        .chars()
        .find(|ch| INVALID_CHARS.contains(ch) || ch.is_control())
    {
        return Err(RenameError::InvalidChar(invalid));
    }
    if proposed.ends_with('.') || proposed.ends_with(' ') {
        return Err(RenameError::TrailingDotOrSpace);
    }
    let stem = proposed.split('.').next().unwrap_or(proposed);
    if RESERVED_STEMS
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return Err(RenameError::ReservedName);
    }
    if proposed.encode_utf16().count() > MAX_NAME_UTF16_UNITS {
        return Err(RenameError::TooLong);
    }
    Ok(proposed.to_string())
}

#[cfg(test)]
#[path = "../../tests/cairn-desktop/rename/tests.rs"]
mod tests;
