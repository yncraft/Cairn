// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{MAX_NAME_UTF16_UNITS, RenameError, validate_name};

#[test]
fn a_name_must_differ_from_the_one_it_replaces() {
    assert_eq!(
        validate_name("notes.txt", "notes.txt"),
        Err(RenameError::Unchanged)
    );
    assert_eq!(
        validate_name("notes.txt", "NOTES.txt"),
        Ok("NOTES.txt".to_string()),
        "a case-only rename changes the displayed name"
    );
}

#[test]
fn empty_and_whitespace_only_names_are_rejected() {
    for current in ["notes.txt", ""] {
        assert_eq!(validate_name(current, ""), Err(RenameError::Empty));
        assert_eq!(validate_name(current, "   "), Err(RenameError::Empty));
        assert_eq!(
            validate_name(current, "\t \u{3000}"),
            Err(RenameError::Empty)
        );
    }
}

#[test]
fn windows_forbidden_characters_are_named() {
    for (proposed, invalid) in [
        ("a<b.txt", '<'),
        ("a>b.txt", '>'),
        ("a:b.txt", ':'),
        ("a\"b.txt", '"'),
        ("a/b.txt", '/'),
        ("a\\b.txt", '\\'),
        ("a|b.txt", '|'),
        ("a?b.txt", '?'),
        ("a*b.txt", '*'),
        ("a\u{7}b.txt", '\u{7}'),
    ] {
        assert_eq!(
            validate_name("notes.txt", proposed),
            Err(RenameError::InvalidChar(invalid)),
            "{proposed}"
        );
    }
}

#[test]
fn a_trailing_dot_or_space_is_rejected() {
    assert_eq!(
        validate_name("notes.txt", "report."),
        Err(RenameError::TrailingDotOrSpace)
    );
    assert_eq!(
        validate_name("notes.txt", "report "),
        Err(RenameError::TrailingDotOrSpace)
    );
    assert_eq!(
        validate_name("notes.txt", "report. "),
        Err(RenameError::TrailingDotOrSpace)
    );
    assert_eq!(
        validate_name("notes.txt", "report.v2"),
        Ok("report.v2".to_string())
    );
}

#[test]
fn windows_device_names_are_reserved_at_any_case_and_extension() {
    for proposed in [
        "CON",
        "con",
        "Con.TXT",
        "PRN.log",
        "aux",
        "Nul.tar.gz",
        "COM1",
        "com9.txt",
        "LPT1",
        "lpt9.log",
    ] {
        assert_eq!(
            validate_name("notes.txt", proposed),
            Err(RenameError::ReservedName),
            "{proposed}"
        );
    }
    for legal in ["CONSOLE.txt", "COM0.txt", "LPT10.txt", "my.CON.txt"] {
        assert_eq!(
            validate_name("notes.txt", legal),
            Ok(legal.to_string()),
            "{legal}"
        );
    }
}

#[test]
fn the_limit_counts_utf16_units() {
    let at_limit = "a".repeat(MAX_NAME_UTF16_UNITS);
    assert_eq!(validate_name("notes.txt", &at_limit), Ok(at_limit.clone()));
    let over_limit = "a".repeat(MAX_NAME_UTF16_UNITS + 1);
    assert_eq!(
        validate_name("notes.txt", &over_limit),
        Err(RenameError::TooLong)
    );
    let wide = "文".repeat(MAX_NAME_UTF16_UNITS + 1);
    assert_eq!(
        validate_name("notes.txt", &wide),
        Err(RenameError::TooLong),
        "one CJK character occupies one UTF-16 unit, but the byte length would lie"
    );
}

#[test]
fn a_legal_name_is_returned_exactly_as_typed() {
    assert_eq!(
        validate_name("notes.txt", " report "),
        Err(RenameError::TrailingDotOrSpace),
        "the editor's own text is not trimmed into legality"
    );
    assert_eq!(
        validate_name("notes.txt", " leading space.txt"),
        Ok(" leading space.txt".to_string())
    );
    assert_eq!(
        validate_name("notes.txt", "文档 (1).md"),
        Ok("文档 (1).md".to_string())
    );
}
