// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{PayloadError, append_payload, extract_payload, has_payload};
#[cfg(all(windows, feature = "gui"))]
use super::{extract_payload_locked, sha256_file};

fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let exe = dir.path().join("CairnSetup.exe");
    let msi = dir.path().join("cairn.msi");
    std::fs::write(&exe, b"MZ fake setup executable").expect("exe");
    std::fs::write(&msi, b"MSI payload bytes").expect("msi");
    (dir, exe, msi)
}

#[test]
fn a_payload_round_trips_byte_for_byte() {
    let (dir, exe, msi) = fixture();
    append_payload(&exe, &msi).expect("append");
    assert!(has_payload(&exe).expect("probe"));

    let extracted = dir.path().join("extracted.msi");
    extract_payload(&exe, &extracted).expect("extract");
    assert_eq!(
        std::fs::read(&extracted).expect("read extracted"),
        std::fs::read(&msi).expect("read source")
    );
}

#[test]
fn embedding_an_empty_msi_fails_with_the_write_side_error() {
    let (_dir, exe, msi) = fixture();
    std::fs::write(&msi, b"").expect("empty msi");
    assert!(matches!(
        append_payload(&exe, &msi),
        Err(PayloadError::EmptyInput)
    ));
}

#[test]
fn an_executable_without_a_footer_is_not_mistaken_for_a_payload() {
    let (dir, exe, _) = fixture();
    assert!(!has_payload(&exe).expect("probe"));
    let extracted = dir.path().join("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::Missing)
    ));
}

#[test]
fn a_corrupt_payload_fails_its_checksum() {
    let (dir, exe, msi) = fixture();
    append_payload(&exe, &msi).expect("append");
    let mut bytes = std::fs::read(&exe).expect("read exe");
    let payload_start = bytes.len() - 24 - b"MSI payload bytes".len();
    bytes[payload_start] ^= 0xff;
    std::fs::write(&exe, bytes).expect("write corrupt exe");

    let extracted = dir.path().join("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::Checksum)
    ));
}

fn pe_fixture(certificate_offset: u32, certificate_size: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 328];
    bytes[0..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64u32.to_le_bytes());
    bytes[64..68].copy_from_slice(b"PE\0\0");
    bytes[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
    bytes[84..86].copy_from_slice(&240u16.to_le_bytes());
    bytes[88..90].copy_from_slice(&0x020bu16.to_le_bytes());
    bytes[196..200].copy_from_slice(&16u32.to_le_bytes());
    bytes[232..236].copy_from_slice(&certificate_offset.to_le_bytes());
    bytes[236..240].copy_from_slice(&certificate_size.to_le_bytes());
    bytes
}

fn patch_certificate_entry(exe: &std::path::Path, offset: u32, size: u32) {
    use std::io::{Seek, SeekFrom, Write};
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(exe)
        .expect("open exe for patch");
    file.seek(SeekFrom::Start(232)).expect("seek entry");
    file.write_all(&offset.to_le_bytes()).expect("write offset");
    file.write_all(&size.to_le_bytes()).expect("write size");
}

fn certificate_tail() -> [u8; 16] {
    let mut tail = [0u8; 16];
    tail[0..4].copy_from_slice(&16u32.to_le_bytes());
    tail[4..6].copy_from_slice(&0x0200u16.to_le_bytes());
    tail[6..8].copy_from_slice(&0x0002u16.to_le_bytes());
    tail[8..16].copy_from_slice(b"CERTCERT");
    tail
}

fn signed_payload_fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    signed_payload_fixture_with_padding(0)
}

fn signed_payload_fixture_with_padding(
    padding: u64,
) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let exe = dir.path().join("CairnSetup.exe");
    let msi = dir.path().join("cairn.msi");
    std::fs::write(&exe, pe_fixture(0, 0)).expect("write pe");
    let msi_bytes = vec![b'x'; (16 + (8 - padding) % 8) as usize];
    std::fs::write(&msi, &msi_bytes).expect("write msi");
    append_payload(&exe, &msi).expect("append");
    let logical_len = std::fs::metadata(&exe).expect("metadata").len();
    assert_eq!(
        logical_len % 8,
        (8 - padding) % 8,
        "padding must align the certificate offset"
    );
    patch_certificate_entry(&exe, (logical_len + padding) as u32, 16);
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&exe)
        .expect("open exe for certificate");
    file.write_all(&vec![0u8; padding as usize])
        .expect("write alignment padding");
    file.write_all(&certificate_tail())
        .expect("write certificate tail");
    (dir, exe, msi)
}

#[test]
fn a_certificate_tail_is_excluded_from_the_logical_end() {
    let (dir, exe, msi) = signed_payload_fixture();
    assert!(has_payload(&exe).expect("probe signed exe"));
    let extracted = dir.path().join("extracted.msi");
    extract_payload(&exe, &extracted).expect("extract from signed exe");
    assert_eq!(
        std::fs::read(&extracted).expect("read extracted"),
        std::fs::read(&msi).expect("read source")
    );
}

#[test]
fn a_certificate_tail_after_alignment_padding_still_extracts() {
    for padding in 1..=7u64 {
        let (dir, exe, msi) = signed_payload_fixture_with_padding(padding);
        assert!(has_payload(&exe).expect("probe padded signed exe"));
        let extracted = dir.path().join("extracted.msi");
        extract_payload(&exe, &extracted).expect("extract padded signed exe");
        assert_eq!(
            std::fs::read(&extracted).expect("read extracted"),
            std::fs::read(&msi).expect("read source")
        );
    }
}

#[test]
fn an_unsigned_pe_round_trips_through_the_logical_end() {
    let dir = tempfile::tempdir().expect("tempdir");
    let exe = dir.path().join("CairnSetup.exe");
    let msi = dir.path().join("cairn.msi");
    std::fs::write(&exe, pe_fixture(0, 0)).expect("write pe");
    std::fs::write(&msi, b"MSI payload data").expect("write msi");
    append_payload(&exe, &msi).expect("append");
    let extracted = dir.path().join("extracted.msi");
    extract_payload(&exe, &extracted).expect("extract");
    assert_eq!(
        std::fs::read(&extracted).expect("read extracted"),
        b"MSI payload data".to_vec()
    );
}

#[test]
fn appending_to_a_signed_executable_without_a_payload_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let exe = dir.path().join("CairnSetup.exe");
    let msi = dir.path().join("cairn.msi");
    std::fs::write(&exe, pe_fixture(328, 16)).expect("write signed pe");
    {
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&exe)
            .expect("open exe");
        file.write_all(&certificate_tail()).expect("write tail");
    }
    std::fs::write(&msi, b"MSI payload data").expect("write msi");
    let before = std::fs::read(&exe).expect("read before");
    assert!(matches!(
        append_payload(&exe, &msi),
        Err(PayloadError::AlreadySigned)
    ));
    assert_eq!(
        std::fs::read(&exe).expect("read after"),
        before,
        "a refused append must not modify the signed executable"
    );
}

#[test]
fn appending_again_to_a_signed_outer_keeps_the_already_embedded_error() {
    let (_dir, exe, msi) = signed_payload_fixture();
    assert!(matches!(
        append_payload(&exe, &msi),
        Err(PayloadError::AlreadyEmbedded)
    ));
}

#[test]
fn a_misaligned_certificate_offset_is_corrupt() {
    let (_dir, exe, _) = signed_payload_fixture();
    patch_certificate_entry(&exe, 369, 16);
    let extracted = exe.with_extension("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::CorruptFooter)
    ));
    assert!(matches!(
        has_payload(&exe),
        Err(PayloadError::CorruptFooter)
    ));
}

#[test]
fn a_certificate_extending_past_the_file_end_is_corrupt() {
    let (_dir, exe, _) = signed_payload_fixture();
    patch_certificate_entry(&exe, 368, 8000);
    let extracted = exe.with_extension("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::CorruptFooter)
    ));
}

#[test]
fn a_pe32_signed_outer_round_trips_through_the_logical_end() {
    let dir = tempfile::tempdir().expect("tempdir");
    let exe = dir.path().join("CairnSetup.exe");
    let msi = dir.path().join("cairn.msi");
    let mut bytes = pe_fixture(0, 0);
    bytes[88..90].copy_from_slice(&0x010bu16.to_le_bytes());
    bytes[180..184].copy_from_slice(&16u32.to_le_bytes());
    std::fs::write(&exe, bytes).expect("write pe32");
    std::fs::write(&msi, b"MSI payload data").expect("write msi");
    append_payload(&exe, &msi).expect("append");
    let logical_len = std::fs::metadata(&exe).expect("metadata").len();
    {
        use std::io::{Seek, SeekFrom, Write as _};
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(&exe)
            .expect("open exe for patch");
        file.seek(SeekFrom::Start(216)).expect("seek entry");
        file.write_all(&(logical_len as u32).to_le_bytes())
            .expect("write offset");
        file.write_all(&16u32.to_le_bytes()).expect("write size");
        file.seek(SeekFrom::End(0)).expect("seek end");
        file.write_all(&certificate_tail())
            .expect("write certificate tail");
    }
    let extracted = dir.path().join("extracted.msi");
    extract_payload(&exe, &extracted).expect("extract from pe32 signed exe");
    assert_eq!(
        std::fs::read(&extracted).expect("read extracted"),
        b"MSI payload data".to_vec()
    );
}

#[test]
fn a_bad_certificate_header_is_corrupt() {
    let (_dir, exe, _) = signed_payload_fixture();
    {
        use std::io::{Seek, SeekFrom, Write as _};
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(&exe)
            .expect("open exe for patch");
        file.seek(SeekFrom::Start(368)).expect("seek certificate");
        file.write_all(&[0u8; 4]).expect("zero certificate length");
    }
    let extracted = exe.with_extension("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::CorruptFooter)
    ));
}

#[test]
fn nonzero_alignment_padding_hides_the_footer() {
    let (_dir, exe, _) = signed_payload_fixture_with_padding(3);
    {
        use std::io::{Seek, SeekFrom, Write as _};
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&exe)
            .expect("open exe for patch");
        file.seek(SeekFrom::Start(232)).expect("seek entry");
        let mut raw = [0u8; 4];
        std::io::Read::read_exact(&mut file, &mut raw).expect("read entry");
        let certificate_offset = u32::from_le_bytes(raw) as u64;
        file.seek(SeekFrom::Start(certificate_offset - 2))
            .expect("seek padding");
        file.write_all(&[0xff]).expect("corrupt padding");
    }
    let extracted = exe.with_extension("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::Missing)
    ));
}

#[test]
fn a_damaged_pe_header_is_corrupt_instead_of_a_guessed_end() {
    let dir = tempfile::tempdir().expect("tempdir");
    let exe = dir.path().join("CairnSetup.exe");
    let mut bytes = vec![0u8; 64];
    bytes[0..2].copy_from_slice(b"MZ");
    std::fs::write(&exe, bytes).expect("write damaged pe");
    let extracted = dir.path().join("out.msi");
    assert!(matches!(
        extract_payload(&exe, &extracted),
        Err(PayloadError::CorruptFooter)
    ));
}

#[cfg(all(windows, feature = "gui"))]
#[test]
fn the_setup_hash_helper_reads_the_whole_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("blob");
    std::fs::write(&path, b"abc").expect("blob");
    let mut file = std::fs::File::open(&path).expect("open");
    assert_eq!(
        sha256_file(&mut file).expect("hash"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[cfg(all(windows, feature = "gui"))]
#[test]
fn a_wrong_setup_hash_is_rejected_before_extraction() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("out.msi");
    let wrong = "0".repeat(64);
    assert!(matches!(
        extract_payload_locked(Some(&wrong), &out),
        Err(PayloadError::SetupHash)
    ));
}

#[test]
fn a_second_append_is_refused() {
    let (_dir, exe, msi) = fixture();
    append_payload(&exe, &msi).expect("first append");
    assert!(matches!(
        append_payload(&exe, &msi),
        Err(PayloadError::AlreadyEmbedded)
    ));
}
