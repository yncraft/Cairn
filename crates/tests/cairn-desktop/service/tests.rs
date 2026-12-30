// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn service_commands_never_fall_through_to_the_window() {
    assert_eq!(command(&[]), None);
    assert_eq!(command(&["--collapsed".into(), "file.txt".into()]), None);
    for flag in [START, STOP] {
        for other in ["--collapsed", START, STOP, "file.txt"] {
            assert_eq!(
                command(&[flag.into(), other.into()]),
                Some(ERROR_INVALID_ARGUMENT)
            );
            assert_eq!(
                command(&[other.into(), flag.into()]),
                Some(ERROR_INVALID_ARGUMENT)
            );
        }
    }
}
