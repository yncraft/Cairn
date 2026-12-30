// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{HttpsUrl, MAX_REDIRECTS, header_block, next_total};
use std::io::ErrorKind;

const HOSTS: &[&str] = &["github.com", "objects.githubusercontent.com"];

#[test]
fn redirect_targets_must_be_absolute_https_urls_on_an_allowlisted_host() {
    let url = HttpsUrl::parse(
        "https://github.com/yncraft/Cairn/releases/download/v1/CairnSetup.exe?x=1#frag",
        HOSTS,
    )
    .expect("allowlisted URL");
    assert_eq!(url.host, "github.com");
    assert_eq!(
        url.target,
        "/yncraft/Cairn/releases/download/v1/CairnSetup.exe?x=1"
    );

    for rejected in [
        "http://github.com/CairnSetup.exe",
        "https://evil.invalid/CairnSetup.exe",
        "https://evil-github.com/CairnSetup.exe",
        "https://user@github.com/CairnSetup.exe",
        "https://github.com:8443/CairnSetup.exe",
        "https://github.com./CairnSetup.exe",
        "/CairnSetup.exe",
        "CairnSetup.exe",
        "https://github.com/ Cai rnSetup.exe",
    ] {
        let err = HttpsUrl::parse(rejected, HOSTS).expect_err("redirect target must be rejected");
        assert!(matches!(err.kind(), ErrorKind::InvalidData), "{rejected}");
    }
    assert_eq!(MAX_REDIRECTS, 8);
}

#[test]
fn request_headers_reject_line_breaks_and_unknown_names() {
    let block = header_block(&[("Accept", "application/vnd.github+json")]).expect("headers");
    assert_eq!(block.last(), Some(&0));
    assert_eq!(
        String::from_utf16_lossy(&block[..block.len() - 1]),
        "Accept: application/vnd.github+json\r\n"
    );
    let err = header_block(&[("Accept", "a\r\nHost: evil")])
        .expect_err("header injection must be rejected");
    assert!(matches!(err.kind(), ErrorKind::InvalidData));
    let err = header_block(&[("Bad Name", "value")]).expect_err("bad header name must be rejected");
    assert!(matches!(err.kind(), ErrorKind::InvalidData));
    let err = header_block(&[("Accept", "value\0tail")])
        .expect_err("NUL in a header value must be rejected");
    assert!(matches!(err.kind(), ErrorKind::InvalidData));
}

#[test]
fn the_size_cap_is_inclusive_and_rejects_overflow() {
    assert_eq!(next_total(0, 10, 10), Some(10));
    assert_eq!(next_total(10, 1, 10), None);
    assert_eq!(next_total(u64::MAX, 1, u64::MAX), None);
}
