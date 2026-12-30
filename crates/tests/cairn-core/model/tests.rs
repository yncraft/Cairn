// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn file_attributes_preserve_writability_independently_of_visibility() {
    assert_eq!(flags_from_win32_attributes(WIN32_ATTR_HIDDEN), FLAG_HIDDEN);
    assert_eq!(
        flags_from_win32_attributes(WIN32_ATTR_HIDDEN | WIN32_ATTR_READONLY),
        FLAG_HIDDEN | FLAG_READONLY
    );
}

#[test]
fn volume_id_roundtrips_every_ascii_drive_letter() {
    for (idx, letter) in ('A'..='Z').enumerate() {
        let id = idx as u16;
        assert_eq!(FileRecord::volume_id_from_drive(letter), Some(id));
        assert_eq!(
            FileRecord::volume_id_from_drive(letter.to_ascii_lowercase()),
            Some(id)
        );
        assert_eq!(FileRecord::drive_from_volume_id(id), Some(letter));
    }
    assert_eq!(FileRecord::volume_id_from_drive('1'), None);
    assert_eq!(FileRecord::volume_id_from_drive('?'), None);
    assert_eq!(FileRecord::drive_from_volume_id(26), None);
    assert_eq!(FileRecord::drive_from_volume_id(u16::MAX), None);
}
