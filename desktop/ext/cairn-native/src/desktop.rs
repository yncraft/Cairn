// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use cairn_protocol::product::AUTOSTART_FLAG;
use nsh_core::element::desktop::register_global_shortcut;
use nsh_core::prelude::*;

#[derive(Debug, Default, JsObject)]
pub struct Launch {
    pub query: Option<String>,
    pub collapsed: bool,
    pub settings: bool,
    pub hidden: bool,
}

impl Launch {
    fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut plan = Self::default();
        for arg in args {
            match arg.as_str() {
                "--collapsed" | "--sidebar-collapsed" => plan.collapsed = true,
                "--open-match" => plan.settings = true,
                AUTOSTART_FLAG => plan.hidden = true,
                text if !text.starts_with('-') && plan.query.is_none() => plan.query = Some(arg),
                _ => {}
            }
        }
        plan
    }
}

#[derive(Clone, Copy, PropEnum)]
pub enum ShortcutState {
    Idle,
    Modifier,
    Key,
    Both,
}

#[derive(Clone, Copy, PropEnum)]
pub enum HotkeyEvent {
    Toggle,
    HotkeyUnavailable,
}

/// Physical pixels relative to the tray icon's display.
#[derive(JsObject)]
pub struct TrayAnchor {
    pub display: nsh_core::desktop::DisplayId,
    pub x: i32,
    pub y: i32,
}

/// Retains the Windows notification icon for the lifetime of the application.
#[class]
pub struct TrayIcon {
    #[cfg(windows)]
    _tray: Option<cairn_desktop::tray::Tray>,
}

#[class]
impl TrayIcon {}

/// Windows application commands owned by the current NSH window.
#[module]
pub struct DesktopShell;

#[module]
impl DesktopShell {
    /// Parses a forwarded launch, or the application process arguments on first launch.
    pub fn launch(args: Option<Vec<String>>) -> Launch {
        if let Some(args) = args {
            return Launch::parse(args);
        }
        #[cfg(feature = "application")]
        return Launch::parse(
            std::env::args_os()
                .skip(1)
                .map(|s| s.to_string_lossy().into_owned()),
        );
        #[cfg(not(feature = "application"))]
        Launch::default()
    }

    /// Whether this executable starts with Windows. Development hosts have no login item.
    pub fn autostart() -> Result<Option<bool>, String> {
        #[cfg(feature = "application")]
        return cairn_desktop::autostart::enabled()
            .map(Some)
            .map_err(|err| err.to_string());
        #[cfg(not(feature = "application"))]
        Ok(None)
    }

    /// Sets the current user's hidden launch at sign-in.
    pub fn set_autostart(enabled: bool) -> Result<(), String> {
        #[cfg(feature = "application")]
        return cairn_desktop::autostart::set_enabled(enabled).map_err(|err| err.to_string());
        #[cfg(not(feature = "application"))]
        {
            let _ = enabled;
            Err("Autostart requires the Cairn application".into())
        }
    }

    /// Reads only the displayed chord while Cairn owns the foreground window.
    pub fn shortcut_state(chord: String) -> ShortcutState {
        match cairn_desktop::shortcut::shortcut_state(&chord) {
            cairn_desktop::shortcut::ShortcutState::Idle => ShortcutState::Idle,
            cairn_desktop::shortcut::ShortcutState::Modifier => ShortcutState::Modifier,
            cairn_desktop::shortcut::ShortcutState::Key => ShortcutState::Key,
            cairn_desktop::shortcut::ShortcutState::Both => ShortcutState::Both,
        }
    }

    /// Registers Ctrl+Alt+Space for interactive sessions outside the synthetic desktop.
    pub fn register_hotkey(#[args(command)] listener: Callback<HotkeyEvent>, _cx: &mut ModuleCx) {
        #[cfg(not(feature = "application"))]
        if crate::synthetic_pipe().is_some() {
            return;
        }
        let toggle = listener.clone();
        let registered = register_global_shortcut("ctrl+alt+space", move || {
            toggle.post(HotkeyEvent::Toggle);
        });
        spawn(async move {
            if !registered.await {
                listener.post(HotkeyEvent::HotkeyUnavailable);
            }
        });
    }

    /// A primary click shows the app. A secondary click positions its menu.
    pub async fn install_tray(
        #[args(anchor)] listener: Callback<Option<TrayAnchor>>,
    ) -> Result<TrayIcon, String> {
        #[cfg(not(windows))]
        {
            let _ = listener;
            Err("The notification icon requires Windows".into())
        }
        #[cfg(windows)]
        {
            use cairn_desktop::tray::{Action, Tray};
            #[cfg(not(feature = "application"))]
            if crate::synthetic_pipe().is_some() {
                return Ok(TrayIcon { _tray: None });
            }
            let (sender, mut events) = tokio::sync::mpsc::unbounded_channel();
            let tray = nsh_core::element::run_on_main_thread(move || {
                Tray::install(move |action| {
                    let _ = sender.send(action);
                })
            })
            .await
            .map_err(|e| e.to_string())??;
            spawn(async move {
                while let Some(action) = events.recv().await {
                    listener.post(match action {
                        Action::Show => None,
                        Action::Menu { display, x, y } => Some(TrayAnchor {
                            display: nsh_core::desktop::DisplayId::from_name(display.as_bytes()),
                            x,
                            y,
                        }),
                    });
                }
            });
            Ok(TrayIcon { _tray: Some(tray) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_applies_flags_and_only_the_first_query() {
        let launch = Launch::parse(
            [
                "--autostart",
                "--collapsed",
                "--unknown",
                "file: 测试",
                "--open-match",
                "ignored",
            ]
            .map(String::from),
        );
        assert!(launch.hidden && launch.collapsed && launch.settings);
        assert_eq!(launch.query.as_deref(), Some("file: 测试"));
        let forwarded = Launch::parse(["--sidebar-collapsed".to_owned()]);
        assert!(forwarded.collapsed);
        assert!(!forwarded.hidden && !forwarded.settings && forwarded.query.is_none());
    }
}
