// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Runs native window tests on a desktop separate from the user's input queue.
#![cfg(windows)]

use std::io;
use std::os::windows::{
    ffi::OsStrExt,
    io::{FromRawHandle, OwnedHandle},
    process::ExitStatusExt,
};
use std::process::ExitStatus;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    Globalization::lstrlenW,
    System::{
        Environment::GetCommandLineW,
        StationsAndDesktops::{
            CloseDesktop, CreateDesktopW, DESKTOP_CREATEMENU, DESKTOP_CREATEWINDOW,
            DESKTOP_ENUMERATE, DESKTOP_HOOKCONTROL, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS,
            HDESK,
        },
        Threading::{
            CreateProcessW, GetExitCodeProcess, GetStartupInfoW, INFINITE, PROCESS_INFORMATION,
            STARTUPINFOW, WaitForSingleObject,
        },
    },
};

struct Desktop(HDESK);

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: this handle belongs to the waiting parent, never to a UI thread.
        unsafe { CloseDesktop(self.0) };
    }
}

/// The child inherits the desktop at startup, before NSH spawns its UI thread.
/// Returns the child's exit status in the parent and `None` inside the test desktop.
pub fn run_isolated() -> io::Result<Option<ExitStatus>> {
    const PREFIX: &str = "CairnTests-";
    let mut startup = STARTUPINFOW::default();
    // SAFETY: startup receives process-owned strings valid for this process's lifetime.
    unsafe { GetStartupInfoW(&mut startup) };
    if !startup.lpDesktop.is_null() {
        // SAFETY: the non-null desktop name is a NUL-terminated Windows string.
        let desktop = unsafe {
            std::slice::from_raw_parts(startup.lpDesktop, lstrlenW(startup.lpDesktop) as usize)
        };
        if String::from_utf16_lossy(desktop).starts_with(PREFIX) {
            return Ok(None);
        }
    }

    let mut name: Vec<_> = format!("{PREFIX}{}\0", std::process::id())
        .encode_utf16()
        .collect();
    let access = DESKTOP_CREATEMENU
        | DESKTOP_CREATEWINDOW
        | DESKTOP_ENUMERATE
        | DESKTOP_HOOKCONTROL
        | DESKTOP_READOBJECTS
        | DESKTOP_WRITEOBJECTS;
    // SAFETY: the name lives through process creation and the handle is not inheritable.
    let handle = unsafe { CreateDesktopW(name.as_ptr(), null(), null(), 0, access, null()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let _desktop = Desktop(handle);
    let exe: Vec<_> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    startup.lpDesktop = name.as_mut_ptr();
    let mut child = PROCESS_INFORMATION::default();
    // SAFETY: CreateProcessW needs a writable copy including the terminator.
    // The child inherits the caller's standard streams, environment and working directory.
    unsafe {
        let raw = GetCommandLineW();
        let mut command = std::slice::from_raw_parts(raw, lstrlenW(raw) as usize + 1).to_vec();
        if CreateProcessW(
            exe.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            0,
            null(),
            null(),
            &startup,
            &mut child,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        drop(OwnedHandle::from_raw_handle(child.hThread));
        let _process = OwnedHandle::from_raw_handle(child.hProcess);
        let mut exit = 0;
        if WaitForSingleObject(child.hProcess, INFINITE) != WAIT_OBJECT_0
            || GetExitCodeProcess(child.hProcess, &mut exit) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Some(ExitStatus::from_raw(exit)))
    }
}
