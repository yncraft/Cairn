// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{WIDE_PATH_INITIAL_CAPACITY, call_wide_path_api, normalized_dos_path};

#[test]
fn normalized_dos_path_restores_unc_and_strips_only_one_verbatim_prefix() {
    assert_eq!(
        normalized_dos_path(r"\\?\UNC\Server\Share\Dir"),
        r"\\server\share\dir"
    );
    assert_eq!(normalized_dos_path(r"\\?\C:\Dir"), r"c:\dir");
    assert_eq!(normalized_dos_path(r"C:\Dir"), r"c:\dir");
    assert_eq!(normalized_dos_path(r"\\?\?\C:\Dir"), r"?\c:\dir");
    assert_eq!(
        normalized_dos_path("//?/UNC/Server/Share"),
        r"\\server\share"
    );
    assert_eq!(
        normalized_dos_path(r"\\?\Unc\Server\Share\Dir"),
        r"\\server\share\dir"
    );
}

#[test]
fn call_wide_path_api_retries_with_the_reported_length() {
    let mut calls = 0u32;
    let units = call_wide_path_api(|pointer, capacity| {
        calls += 1;
        if capacity as usize <= WIDE_PATH_INITIAL_CAPACITY {
            return capacity + 8;
        }
        // SAFETY: call_wide_path_api passes a writable buffer of capacity units.
        unsafe {
            *pointer = u16::from(b'a');
            *pointer.add(1) = u16::from(b'b');
        }
        2
    })
    .expect("wide path fits after one retry");
    assert_eq!(units, [u16::from(b'a'), u16::from(b'b')]);
    assert_eq!(calls, 2);
}

#[test]
fn call_wide_path_api_bounds_retries_and_capacity() {
    let mut calls = 0u32;
    let err = call_wide_path_api(|_pointer, capacity| {
        calls += 1;
        capacity
    })
    .expect_err("an unconverging query is refused");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(calls, 5);

    let err = call_wide_path_api(|_pointer, _capacity| 65537)
        .expect_err("an over-capacity query is refused");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}
