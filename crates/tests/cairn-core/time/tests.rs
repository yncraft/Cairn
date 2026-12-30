// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{filetime_ticks_to_unix_seconds, timestamp_to_unix_seconds};

#[test]
fn a_unix_second_count_stays_as_it_is() {
    assert_eq!(timestamp_to_unix_seconds(0), 0);
    assert_eq!(timestamp_to_unix_seconds(1_700_000_000), 1_700_000_000);
}

#[test]
fn a_filetime_becomes_the_unix_second_it_names() {
    assert_eq!(timestamp_to_unix_seconds(116_444_736_000_000_000), 0);
    assert_eq!(
        timestamp_to_unix_seconds(116_444_736_010_000_000),
        1,
        "one second past the epoch"
    );
    assert_eq!(
        timestamp_to_unix_seconds(1_700_000_000 * 10_000_000 + 116_444_736_000_000_000),
        1_700_000_000
    );
}

#[test]
fn a_tick_count_before_the_epoch_reads_as_the_epoch() {
    assert_eq!(filetime_ticks_to_unix_seconds(0), 0);
    assert_eq!(filetime_ticks_to_unix_seconds(116_444_736_000_000_000), 0);
    assert_eq!(filetime_ticks_to_unix_seconds(116_444_736_010_000_000), 1);
}
