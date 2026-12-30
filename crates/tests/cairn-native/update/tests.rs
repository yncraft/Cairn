// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn progress_uses_exact_bytes_even_when_display_sizes_round_to_the_same_value() {
    let progress = DownloadProgress::from_bytes(2047, Some(2048));
    assert_eq!(progress.received, format_size_bytes(2048));
    assert_eq!(progress.total, Some(format_size_bytes(2048)));
    assert_eq!(progress.fraction, Some(2047.0 / 2048.0));
    assert_eq!(DownloadProgress::from_bytes(50, None).fraction, None);
    assert_eq!(DownloadProgress::from_bytes(50, None).total, None);
    assert_eq!(DownloadProgress::from_bytes(50, Some(0)).fraction, None);
    assert_eq!(DownloadProgress::from_bytes(50, Some(0)).total, None);
    assert_eq!(
        DownloadProgress::from_bytes(51, Some(50)).fraction,
        Some(1.0)
    );
}

#[test]
fn stale_commands_cannot_skip_verification_or_repeat_an_install() {
    let assert_unavailable = |result: Result<DownloadedApp, String>| {
        assert_eq!(result.err().as_deref(), Some(ACTION_UNAVAILABLE));
    };
    let mut idle = Stage::Idle;
    assert_unavailable(idle.begin_install());
    assert!(idle.begin_download().is_ok());
    assert_eq!(
        idle.begin_download().err().as_deref(),
        Some(ACTION_UNAVAILABLE)
    );
    assert_unavailable(idle.begin_install());

    let app = DownloadedApp {
        version: update::current_version(),
        path: std::path::PathBuf::from(cairn_protocol::product::SETUP_EXE_NAME),
        sha256: "0".repeat(64),
        size: None,
    };
    let mut ready = Stage::Ready(app);
    assert_eq!(
        ready.begin_download().err().as_deref(),
        Some(ACTION_UNAVAILABLE),
        "a verified installer is installed, not downloaded again"
    );
    assert!(ready.begin_install().is_ok());
    assert_unavailable(ready.begin_install());
}
