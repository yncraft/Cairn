// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Display formats for counts, sizes and indexed file properties.

include!("../../cairn-shared/format_count.rs");

/// Formats a raw byte count into a human-readable string with units (B, KB, MB, GB, TB).
pub fn format_size_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let value = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if value < MB {
        format!("{:.1} KB", value / KB)
    } else if value < GB {
        format!("{:.1} MB", value / MB)
    } else if value < TB {
        format!("{:.2} GB", value / GB)
    } else {
        format!("{:.2} TB", value / TB)
    }
}

/// Formats media duration as minutes and seconds, including hours when present.
pub fn format_length_ms(ms: Option<u64>) -> String {
    let Some(ms) = ms.filter(|&ms| ms > 0) else {
        return String::new();
    };
    let total_secs = ms / 1000;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

/// Formats an optional text property for its table cell.
pub fn format_property_text(value: Option<&str>) -> &str {
    value.unwrap_or_default().trim()
}

/// Formats the width and height in pixels when both are available.
pub fn format_dimensions(dims: Option<(u32, u32)>) -> String {
    match dims {
        Some((w, h)) if w > 0 && h > 0 => format!("{w} × {h}"),
        _ => String::new(),
    }
}

/// Formats a frame rate stored in thousandths of a frame per second.
pub fn format_framerate_mfps(mfps: Option<u32>) -> String {
    let Some(mfps) = mfps.filter(|&r| r > 0) else {
        return String::new();
    };
    let whole = mfps / 1000;
    let rem = mfps % 1000;
    if rem == 0 {
        format!("{whole} fps")
    } else {
        let frac = format!("{rem:03}");
        format!("{whole}.{} fps", frac.trim_end_matches('0'))
    }
}

#[cfg(test)]
#[path = "../../tests/cairn-core/format/tests.rs"]
mod tests;
