// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Physical key feedback for visible shortcut hints.

#[cfg(windows)]
fn virtual_key(label: &str) -> Option<u16> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_CONTROL, VK_DELETE, VK_F2, VK_LEFT, VK_MENU, VK_OEM_5, VK_RETURN, VK_RIGHT, VK_SHIFT,
    };
    let key = match label {
        "Ctrl" => VK_CONTROL,
        "Shift" => VK_SHIFT,
        "Alt" => VK_MENU,
        "←" => VK_LEFT,
        "→" => VK_RIGHT,
        "\\" => VK_OEM_5,
        "Enter" => VK_RETURN,
        "Del" => VK_DELETE,
        "F2" => VK_F2,
        _ => {
            return match label.as_bytes() {
                [letter @ b'A'..=b'Z'] => Some(u16::from(*letter)),
                _ => None,
            };
        }
    };
    Some(key.0)
}

/// Samples the visible keycaps only while Cairn owns the foreground window.
#[cfg(windows)]
pub fn pressed_shortcut_keys(mut labels: Vec<String>) -> Vec<String> {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::GetAsyncKeyState,
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };

    let mut owner = 0;
    // SAFETY: the foreground HWND may be null and owner is writable for the call.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
    if owner != std::process::id() {
        return Vec::new();
    }
    labels.retain(|label| {
        virtual_key(label).is_some_and(|vk| {
            // SAFETY: virtual_key returns a Win32 virtual-key code.
            unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
        })
    });
    labels
}

#[cfg(not(windows))]
pub fn pressed_shortcut_keys(_labels: Vec<String>) -> Vec<String> {
    Vec::new()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn menu_and_tooltip_keycaps_have_distinct_windows_keys() {
        let labels = [
            "Ctrl", "Shift", "Alt", "Enter", "Del", "F2", "←", "→", "\\", "A", "B", "C", "F", "I",
            "N", "R", "T", "U", "V", "W", "X", "Y", "Z",
        ];
        let mut mapped = std::collections::HashSet::new();
        for label in labels {
            assert!(mapped.insert(virtual_key(label).expect(label)), "{label}");
        }
        assert_eq!(virtual_key("F2"), Some(0x71));
        assert_eq!(virtual_key("N"), Some(0x4e));
        assert_eq!(virtual_key("Ctrl+N"), None);
    }
}
