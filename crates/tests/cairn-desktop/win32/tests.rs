// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn an_hresult_from_win32_carries_the_win32_code() {
    assert_eq!(win32_code_from_hresult(0x8007_0005u32 as i32), Some(5));
    assert_eq!(win32_code_from_hresult(0), None);
    assert_eq!(win32_code_from_hresult(0x8004_0000u32 as i32), None);
}
