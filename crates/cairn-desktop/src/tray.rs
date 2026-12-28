// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! The notification icon lives on NSH's UI thread, independently of the search window.

use std::{
    mem::size_of,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{
        DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
        MONITORINFO, MONITORINFOEXW, MonitorFromPoint,
    },
    UI::{
        Shell::{
            DefSubclassProc, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
            NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
            RemoveWindowSubclass, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW,
            SetWindowSubclass, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DestroyIcon, DestroyWindow, EDD_GET_DEVICE_INTERFACE_NAME,
            PostMessageW, RegisterWindowMessageW, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_NCDESTROY,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    },
};
use windows::core::{HSTRING, PCWSTR, w};

const ACTIVATE: u32 = WM_APP + 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

#[derive(Debug)]
pub enum Action {
    Show,
    Menu { display: String, x: i32, y: i32 },
}

fn menu_position(point: POINT) -> windows::core::Result<Action> {
    let mut monitor = MONITORINFOEXW::default();
    monitor.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    // SAFETY: the monitor and device structures have their full sizes and own their names.
    unsafe {
        let screen = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, (&raw mut monitor).cast::<MONITORINFO>()).ok()?;
        let name = PCWSTR(monitor.szDevice.as_ptr());
        let identified =
            EnumDisplayDevicesW(name, 0, &mut device, EDD_GET_DEVICE_INTERFACE_NAME).as_bool();
        let display_interface = if identified && device.DeviceID[0] != 0 {
            PCWSTR(device.DeviceID.as_ptr())
        } else {
            name
        };
        let bounds = monitor.monitorInfo.rcMonitor;
        Ok(Action::Menu {
            display: display_interface.to_string()?,
            x: point.x - bounds.left,
            y: point.y - bounds.top,
        })
    }
}

#[derive(Clone, Copy)]
struct LiveTray {
    hwnd: isize,
    uid: u32,
    published: bool,
}

impl LiveTray {
    fn hwnd(self) -> HWND {
        HWND(self.hwnd as *mut std::ffi::c_void)
    }

    fn delete_data(self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd(),
            uID: self.uid,
            ..Default::default()
        }
    }
}

struct Icon {
    data: NOTIFYICONDATAW,
    dispatch: Box<dyn Fn(Action)>,
    live: Arc<Mutex<Option<LiveTray>>>,
}

impl Icon {
    fn publish(&self) -> windows::core::Result<()> {
        use windows::Win32::Foundation::ERROR_INVALID_WINDOW_HANDLE;
        let missing =
            || windows::core::Error::from_hresult(ERROR_INVALID_WINDOW_HANDLE.to_hresult());
        {
            let mut slot = self.live.lock().unwrap_or_else(PoisonError::into_inner);
            slot.as_mut().ok_or_else(missing)?.published = false;
        }
        // SAFETY: the local Rc keeps the icon alive across reentrant shell calls.
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &self.data).ok()?;
            let result = Shell_NotifyIconW(NIM_SETVERSION, &self.data)
                .ok()
                .and_then(|()| {
                    let mut slot = self.live.lock().unwrap_or_else(PoisonError::into_inner);
                    slot.as_mut().ok_or_else(missing)?.published = true;
                    Ok(())
                });
            if result.is_err() {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            }
            result
        }
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: SHGFI_ICON transfers ownership of this icon to the caller.
        unsafe {
            let _ = DestroyIcon(self.data.hIcon);
        }
    }
}

unsafe extern "system" fn receive(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    created: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: the subclass holds one owning `Rc<Icon>` until `WM_NCDESTROY` reclaims it.
    // Cloning a local guard keeps `Icon` alive if `Shell_NotifyIconW` or `dispatch` re-enters
    // `WM_NCDESTROY` before `receive` returns.
    unsafe {
        let ptr = data as *const Icon;
        Rc::increment_strong_count(ptr);
        let icon = Rc::from_raw(ptr);
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(receive), created);
            let target = icon
                .live
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            if target.is_some_and(|live| live.published) {
                let _ = Shell_NotifyIconW(NIM_DELETE, &icon.data);
            }
            drop(Rc::from_raw(ptr));
        } else if msg == created as u32 {
            if let Err(error) = icon.publish() {
                tracing::error!(%error, "restore notification icon");
            }
        } else if msg == ACTIVATE {
            match l.0 as u32 & 0xffff {
                NIN_SELECT | NIN_KEYSELECT => (icon.dispatch)(Action::Show),
                WM_CONTEXTMENU => {
                    let point = POINT {
                        x: w.0 as i16 as i32,
                        y: (w.0 >> 16) as i16 as i32,
                    };
                    match menu_position(point) {
                        Ok(action) => (icon.dispatch)(action),
                        Err(error) => tracing::error!(%error, "locate notification icon"),
                    }
                }
                _ => {}
            }
            return LRESULT(0);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

pub struct Tray {
    live: Arc<Mutex<Option<LiveTray>>>,
}

impl Tray {
    /// Installs one application icon. Call from the Windows UI thread with a live message loop.
    pub fn install(dispatch: impl Fn(Action) + 'static) -> Result<Self, String> {
        let (tray, icon) = Self::listen(dispatch)?;
        icon.publish().map_err(|e| e.to_string())?;
        Ok(tray)
    }

    fn listen(dispatch: impl Fn(Action) + 'static) -> Result<(Self, Rc<Icon>), String> {
        let file = HSTRING::from(
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .as_os_str(),
        );
        let mut info = SHFILEINFOW::default();
        // SAFETY: the STATIC window receives shell broadcasts on the platform's message loop.
        // The `Rc<Icon>` allocation stays at the same address while owned by its subclass.
        unsafe {
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            if created == 0 {
                return Err("register TaskbarCreated".into());
            }
            if SHGetFileInfoW(
                &file,
                Default::default(),
                Some(&mut info),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_SMALLICON,
            ) == 0
            {
                return Err("load notification icon".into());
            }
            let hwnd = match CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("Cairn"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            ) {
                Ok(hwnd) => hwnd,
                Err(error) => {
                    let _ = DestroyIcon(info.hIcon);
                    return Err(error.to_string());
                }
            };
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                hIcon: info.hIcon,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: ACTIVATE,
                ..Default::default()
            };
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let name = w!("Cairn");
            let tip = name.as_wide();
            data.szTip[..tip.len()].copy_from_slice(tip);
            let live = Arc::new(Mutex::new(Some(LiveTray {
                hwnd: hwnd.0 as isize,
                uid: data.uID,
                published: false,
            })));
            let state = Rc::new(Icon {
                data,
                dispatch: Box::new(dispatch),
                live: Arc::clone(&live),
            });
            let raw = Rc::into_raw(Rc::clone(&state));
            if !SetWindowSubclass(hwnd, Some(receive), created as usize, raw as usize).as_bool() {
                drop(Rc::from_raw(raw));
                let _ = DestroyWindow(hwnd);
                return Err("attach notification icon".into());
            }
            Ok((Self { live }, state))
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let target = {
            let mut guard = self.live.lock().unwrap_or_else(PoisonError::into_inner);
            let target = guard.take();
            if let Some(live) = target {
                // SAFETY: `WM_NCDESTROY` cannot finish destroying `hwnd` while we hold `self.live`,
                // and `PostMessageW` is non-blocking so it cannot re-enter `receive`.
                unsafe {
                    let _ = PostMessageW(Some(live.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            target
        };
        if let Some(live) = target.filter(|live| live.published) {
            let data = live.delete_data();
            // SAFETY: removing `(hWnd, uID)` synchronously ensures process exit does not leave
            // an orphaned notification icon if the message loop stops before `WM_NCDESTROY`.
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SendMessageW,
    };

    #[test]
    fn shell_notifications_distinguish_activation_from_the_context_menu() {
        let (send, events) = std::sync::mpsc::channel();
        let (tray, icon) = Tray::listen(move |event| {
            let _ = send.send(event);
        })
        .unwrap();
        let data = icon.data;
        drop(icon);
        // SAFETY: the hidden owner and its message queue belong to this test thread.
        unsafe {
            let notify = |event: u32| {
                let id = (data.uID << 16) | event;
                SendMessageW(
                    data.hWnd,
                    data.uCallbackMessage,
                    Some(WPARAM((43 << 16) | 31)),
                    Some(LPARAM(id as isize)),
                );
            };
            notify(NIN_SELECT);
            notify(NIN_KEYSELECT);
            notify(WM_CONTEXTMENU);
            assert!(matches!(events.try_recv(), Ok(Action::Show)));
            assert!(matches!(events.try_recv(), Ok(Action::Show)));
            let Action::Menu { display, x, y } = events.try_recv().unwrap() else {
                panic!("expected tray menu")
            };
            assert!(!display.is_empty());
            assert_eq!((x, y), (31, 43));
            drop(tray);
            let mut close = MSG::default();
            assert!(
                PeekMessageW(&mut close, Some(data.hWnd), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool()
            );
            DispatchMessageW(&close);
            assert_eq!(
                events.try_recv().unwrap_err(),
                std::sync::mpsc::TryRecvError::Disconnected
            );
        }
    }

    #[test]
    fn reentrant_destroy_during_dispatch_and_subsequent_drop_stay_sound() {
        let hwnd_slot = std::rc::Rc::new(std::cell::Cell::new(0isize));
        let slot_for_cb = std::rc::Rc::clone(&hwnd_slot);
        let (send, events) = std::sync::mpsc::channel();
        let (tray, icon) = Tray::listen(move |event| {
            let _ = send.send(event);
            let raw = slot_for_cb.get();
            if raw != 0 {
                // SAFETY: the test thread owns this hidden STATIC window.
                unsafe {
                    let _ = DestroyWindow(HWND(raw as *mut std::ffi::c_void));
                }
            }
        })
        .unwrap();
        let data = icon.data;
        drop(icon);
        hwnd_slot.set(data.hWnd.0 as isize);
        // SAFETY: the hidden owner and its message queue belong to this test thread.
        unsafe {
            let id = (data.uID << 16) | NIN_SELECT;
            SendMessageW(
                data.hWnd,
                data.uCallbackMessage,
                Some(WPARAM(0)),
                Some(LPARAM(id as isize)),
            );
            assert!(matches!(events.try_recv(), Ok(Action::Show)));
            assert_eq!(
                events.try_recv().unwrap_err(),
                std::sync::mpsc::TryRecvError::Disconnected
            );
            assert!(tray.live.lock().unwrap().is_none());
            drop(tray);
            let mut close = MSG::default();
            assert!(
                !PeekMessageW(&mut close, Some(data.hWnd), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool()
            );
        }
    }
}
