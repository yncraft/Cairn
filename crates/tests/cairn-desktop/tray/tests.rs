// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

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
        assert!(PeekMessageW(&mut close, Some(data.hWnd), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool());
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
