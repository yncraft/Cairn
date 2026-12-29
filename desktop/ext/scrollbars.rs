// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use nsh_core::prelude::*;

/// Scroll indicator preferences shared by the search and maintenance windows.
#[module]
pub struct ScrollbarSettings;

#[module]
impl ScrollbarSettings {
    /// Reads the current Windows setting, including changes made while the window was inactive.
    pub fn auto_hide() -> Result<bool, String> {
        #[cfg(windows)]
        return windows::UI::ViewManagement::UISettings::new()
            .and_then(|settings| settings.AutoHideScrollBars())
            .map_err(|error| error.to_string());

        #[cfg(not(windows))]
        Ok(false)
    }
}
