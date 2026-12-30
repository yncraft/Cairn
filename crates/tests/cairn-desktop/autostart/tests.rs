// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn login_command_quotes_the_path_and_requests_a_hidden_start() {
    assert_eq!(
        command(Path::new(r"C:\Program Files\搜索\Cairn.exe")),
        r#""C:\Program Files\搜索\Cairn.exe" --autostart"#
    );
}
