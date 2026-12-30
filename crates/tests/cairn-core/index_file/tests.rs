// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use std::mem::offset_of;

fn sample_record() -> FileRecord {
    FileRecord {
        frn: 0x1122_3344_5566_7788,
        parent_idx: 0x99AA_BBCC,
        name_offset: 0x0102_0304,
        name_len: 0x0506,
        ext_offset: 0x0708,
        volume_id: 0x090A,
        flags: 0x0B0C,
        size: 0x0D0E_0F10_1112_1314,
        modified_ts: -2,
        created_ts: 1_700_000_000,
    }
}

#[test]
fn the_record_layout_matches_the_encoded_form() {
    assert_eq!(size_of::<FileRecord>(), 48);
    assert_eq!(offset_of!(FileRecord, frn), 0);
    assert_eq!(offset_of!(FileRecord, parent_idx), 8);
    assert_eq!(offset_of!(FileRecord, name_offset), 12);
    assert_eq!(offset_of!(FileRecord, name_len), 16);
    assert_eq!(offset_of!(FileRecord, ext_offset), 18);
    assert_eq!(offset_of!(FileRecord, volume_id), 20);
    assert_eq!(offset_of!(FileRecord, flags), 22);
    assert_eq!(offset_of!(FileRecord, size), 24);
    assert_eq!(offset_of!(FileRecord, modified_ts), 32);
    assert_eq!(offset_of!(FileRecord, created_ts), 40);
}

#[test]
fn a_record_round_trips_through_its_encoded_form() {
    let record = sample_record();
    let mut bytes = [0u8; RECORD_SIZE];
    encode_record(&record, &mut bytes);
    assert_eq!(decode_record(&bytes), record);

    assert_eq!(&bytes[0..8], &0x1122_3344_5566_7788u64.to_le_bytes());
    assert_eq!(&bytes[22..24], &0x0B0Cu16.to_le_bytes());
}

#[test]
fn the_header_round_trips_and_keeps_flag_bytes_in_place() {
    let header = IndexHeader {
        drive_letter: 'C',
        directory_sizes_valid: true,
        baseline_complete: true,
        volume_serial: 0x0102_0304_0506_0708,
        journal_id: 42,
        last_usn: -7,
        record_count: 3,
        arena_len: 100,
        folded_len: 100,
        checksum: 0xDEAD_BEEF,
    };
    let bytes = header.encode();
    assert_eq!(bytes[HEADER_DIRECTORY_SIZES_VALID], 1);
    assert_eq!(bytes[HEADER_BASELINE_COMPLETE], 1);
    assert_eq!(bytes[15], 0);
    assert!(bytes[56..64].iter().all(|byte| *byte == 0));
    assert_eq!(IndexHeader::decode(&bytes), Ok(header));

    let mut cleared = bytes;
    cleared[HEADER_DIRECTORY_SIZES_VALID] = 0;
    let decoded = IndexHeader::decode(&cleared).expect("validity byte decodes");
    assert!(!decoded.directory_sizes_valid);
    assert!(decoded.baseline_complete);
}

#[test]
fn the_header_rejects_bad_magic_and_versions() {
    let header = IndexHeader {
        drive_letter: 'D',
        directory_sizes_valid: false,
        baseline_complete: true,
        volume_serial: 0,
        journal_id: 0,
        last_usn: 0,
        record_count: 0,
        arena_len: 0,
        folded_len: 0,
        checksum: 0,
    };

    let mut bad_magic = header.encode();
    bad_magic[0] = b'X';
    assert_eq!(
        IndexHeader::decode(&bad_magic),
        Err(IndexFileError::InvalidMagic)
    );

    let mut old_version = header.encode();
    old_version[8..12].copy_from_slice(&1u32.to_le_bytes());
    assert_eq!(
        IndexHeader::decode(&old_version),
        Err(IndexFileError::UnsupportedVersion(1))
    );

    let mut newer_version = header.encode();
    newer_version[8..12].copy_from_slice(&(INDEX_VERSION + 1).to_le_bytes());
    assert_eq!(
        IndexHeader::decode(&newer_version),
        Err(IndexFileError::UnsupportedVersion(INDEX_VERSION + 1))
    );
}
