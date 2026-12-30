// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

const MANIFEST: &str = include_str!("../../../cairn-desktop/tests/fixtures/signed-latest.json");
const SIGNATURE: &str =
    include_str!("../../../cairn-desktop/tests/fixtures/signed-latest.json.sig");

#[test]
fn a_signed_manifest_offers_its_windows_asset_only_to_older_versions() {
    let available = parse_available(
        MANIFEST.as_bytes(),
        SIGNATURE.trim().as_bytes(),
        &current_version(),
    )
    .expect("signed manifest")
    .expect("newer version");
    assert_eq!(available.version, "1.0.0");
    assert_eq!(
        available.sha256.as_deref(),
        Some("8687aa6d20efe3621c3b689984db0c9adebb383accc870ff9e524f266faba398")
    );
    assert_eq!(available.size, Some(22));
    assert!(available.url.ends_with("Cairn-1.0.0-windows-x86_64.zip"));
    assert!(
        parse_available(MANIFEST.as_bytes(), SIGNATURE.trim().as_bytes(), "1.0.0")
            .expect("same version")
            .is_none(),
        "the same or an older version is never offered"
    );
    assert!(
        parse_available(MANIFEST.as_bytes(), SIGNATURE.trim().as_bytes(), "2.0.0")
            .expect("newer current")
            .is_none()
    );
}

#[test]
fn a_tampered_manifest_or_signature_is_rejected() {
    let tampered_body = MANIFEST.replacen("8687aa6d", "00000000", 1);
    assert_eq!(
        parse_available(
            tampered_body.as_bytes(),
            SIGNATURE.trim().as_bytes(),
            &current_version()
        ),
        Err(UpdateError::Data)
    );
    let mut signature = SIGNATURE.trim().as_bytes().to_vec();
    signature[0] = b'A';
    assert_eq!(
        parse_available(MANIFEST.as_bytes(), &signature, &current_version()),
        Err(UpdateError::Data)
    );
    assert_eq!(
        parse_available(MANIFEST.as_bytes(), b"", &current_version()),
        Err(UpdateError::Data),
        "an unsigned manifest is refused once a public key is set"
    );
}

#[test]
fn release_tags_compare_numerically_not_lexically() {
    let v = |parts: &[u64]| {
        parts
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(".")
    };
    assert!(is_newer(&format!("v{}", v(&[1, 1, 10])), &v(&[1, 1, 9])));
    assert!(is_newer(&format!("v{}", v(&[2, 0, 0])), &v(&[1, 9, 9])));
    let current = v(&[1, 1, 0]);
    assert!(!is_newer(&format!("v{current}"), &current));
    assert!(!is_newer(&v(&[0, 0, 9]), &current));
    assert!(!is_newer(&v(&[2]), &v(&[1, 9])));
    let stable = v(&[3, 0, 0]);
    assert!(!is_newer(&format!("{stable}+build.1"), &stable));
    assert!(!is_newer(&stable, &format!("{stable}+build.1")));
    assert!(is_newer(&stable, &format!("{stable}-beta.1")));
    assert!(!is_newer(&format!("{stable}-beta.1"), &stable));
    assert_eq!(
        normalize_version(&format!(" V{} ", v(&[1, 2, 3]))),
        v(&[1, 2, 3])
    );
}

#[test]
fn asset_versions_cannot_escape_the_update_directory() {
    let version = format!("{}.{}.{}", 1, 2, 3);
    assert_eq!(safe_version("v1.2.3/../x"), "v1.2.3..x");
    assert!(safe_version(&version).starts_with(&version));
}

#[test]
fn cleanup_updates_dir_removes_downloaded_installers_and_stages_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let stale_exe = dir.path().join("CairnSetup-998.0.0.exe");
    let stale_tmp = dir.path().join("CairnSetup-999.0.0.123.0.tmp");
    let keep_file = dir.path().join("notes.txt");
    let keep_dir = dir.path().join("CairnSetup-nested");

    std::fs::write(&stale_exe, b"old installer").expect("write exe");
    std::fs::write(&stale_tmp, b"partial stage").expect("write tmp");
    std::fs::write(&keep_file, b"keep").expect("write unrelated file");
    std::fs::create_dir_all(&keep_dir).expect("create nested dir");

    cleanup_updates_dir(dir.path());

    assert!(
        !stale_exe.exists(),
        "stale setup executable must be removed"
    );
    assert!(
        !stale_tmp.exists(),
        "stale staging temp file must be removed"
    );
    assert!(keep_file.exists(), "unrelated files must stay intact");
    assert!(keep_dir.exists(), "directories must not be removed");
}

#[tokio::test]
#[ignore = "requires network access to the GitHub release manifest"]
async fn the_update_manifest_reaches_the_release() {
    let _ = download_app_update(|_, _| {})
        .await
        .expect("manifest answered");
}
