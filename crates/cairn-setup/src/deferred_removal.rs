// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! The running uninstaller holds its executable and log open. Record pending paths before
//! starting the worker. After exit it may remove only those paths and empty directories,
//! since users can add files while cleanup is pending.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::PRODUCT_FILES;
use crate::platform::open_cleanup_handle;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct DeferredCleanup {
    pub residual_files: Vec<String>,
    pub folder_remaining: bool,
    pub result_path: Option<PathBuf>,
}

impl DeferredCleanup {
    pub fn residual_warning(&self) -> Option<String> {
        if self.residual_files.is_empty() && !self.folder_remaining {
            return None;
        }
        let status = self.result_path.as_ref().map_or_else(
            || "no status file".to_string(),
            |path| format!("status: {}", path.display()),
        );
        if self.residual_files.is_empty() {
            return Some(format!("install folder: the folder remains; {status}"));
        }
        Some(format!(
            "install folder: {} product files remain ({}); {status}",
            self.residual_files.len(),
            self.residual_files.join(", ")
        ))
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct FolderRemoval {
    files: Vec<String>,
    folder_remaining: bool,
}

impl FolderRemoval {
    fn nothing_remains(&self) -> bool {
        self.files.is_empty() && !self.folder_remaining
    }

    fn describe(&self) -> String {
        if self.files.is_empty() {
            "the install folder remains".to_string()
        } else {
            format!("{} product files remain", self.files.len())
        }
    }
}

const CLEANUP_SCRIPT: &str = "\
$ErrorActionPreference = 'Stop'; \
$result = $env:CAIRN_CLEANUP_RESULT; \
$p = [int]$env:CAIRN_CLEANUP_PID; \
if ($p -gt 0) { \
    $proc = $null; \
    try { $proc = [System.Diagnostics.Process]::GetProcessById($p) } catch [System.ArgumentException] { } catch { exit 2 }; \
    if ($null -ne $proc -and -not $proc.HasExited) { \
        $path = $null; \
        try { $path = $proc.Path } catch { if (-not $proc.HasExited) { exit 2 } }; \
        if (-not $proc.HasExited) { \
            if ($path -ine $env:CAIRN_CLEANUP_EXE) { exit 2 }; \
            $proc.WaitForExit() \
        } \
    } \
}; \
$paths = @($env:CAIRN_CLEANUP_PATHS -split \"`n\" | Where-Object { $_ }); \
$remaining = @(); \
for ($i = 0; $i -lt 20; $i++) { \
    $remaining = @(); \
    foreach ($t in $paths) { \
        try { \
            if ([System.IO.File]::Exists($t)) { \
                Remove-Item -LiteralPath $t -Force -ErrorAction Stop \
            } elseif ([System.IO.Directory]::Exists($t)) { \
                [System.IO.Directory]::Delete($t, $false) \
            } \
        } catch { }; \
        if ([System.IO.File]::Exists($t) -or [System.IO.Directory]::Exists($t)) { $remaining += $t } \
    }; \
    if ($remaining.Count -eq 0) { break }; \
    Start-Sleep -Milliseconds 250 \
}; \
$outcome = 'complete'; \
if ($remaining.Count -gt 0) { \
    $outcome = 'pending=' + ($remaining -join ';') \
}; \
[System.IO.File]::WriteAllText($result, $outcome)";

fn remove_verified_file(path: &Path) -> std::io::Result<()> {
    let handle = open_cleanup_handle(path)?;
    let attributes = handle.verify(path)?;
    if attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{} is a directory, not a product file", path.display()),
        ));
    }
    handle.delete(false)
}

fn remove_install_folder_now(install_dir: &Path) -> FolderRemoval {
    let mut files = Vec::new();
    for name in PRODUCT_FILES {
        let path = install_dir.join(name);
        if !path.is_file() {
            continue;
        }
        match remove_verified_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => files.push(name.to_string()),
        }
    }
    let folder_remaining = if files.is_empty() {
        match std::fs::remove_dir(install_dir) {
            Ok(()) => false,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(_) => true,
        }
    } else {
        false
    };
    FolderRemoval {
        files,
        folder_remaining,
    }
}

fn cleanup_residuals(remaining: &[String], own_image: Option<&str>) -> Vec<String> {
    remaining
        .iter()
        .filter(|name| !own_image.is_some_and(|own| name.eq_ignore_ascii_case(own)))
        .cloned()
        .collect()
}

fn own_image_name() -> Option<String> {
    std::env::current_exe().ok().and_then(|exe| {
        exe.file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
    })
}

fn line_separated(paths: &[PathBuf]) -> std::ffi::OsString {
    let mut list = std::ffi::OsString::new();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            list.push("\n");
        }
        list.push(path);
    }
    list
}

fn cleanup_command(
    paths: &[PathBuf],
    waiting_pid: u32,
    waiting_exe: &Path,
    result_path: &Path,
) -> Command {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let mut command = Command::new(
        crate::platform::system_directory().join(r"WindowsPowerShell\v1.0\powershell.exe"),
    );
    command
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            CLEANUP_SCRIPT,
        ])
        .env("CAIRN_CLEANUP_PATHS", line_separated(paths))
        .env("CAIRN_CLEANUP_PID", waiting_pid.to_string())
        .env("CAIRN_CLEANUP_EXE", waiting_exe)
        .env("CAIRN_CLEANUP_RESULT", result_path)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(crate::platform::CREATE_NO_WINDOW);
    command
}

fn start_worker(paths: &[PathBuf], record: &str) -> Result<PathBuf, String> {
    let own_exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let result_path = crate::platform::log_path(record).map_err(|error| error.to_string())?;
    let manifest = paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    if let Err(error) = std::fs::write(&result_path, format!("pending={manifest}\n")) {
        return Err(format!("the cleanup record could not be written: {error}"));
    }
    cleanup_command(paths, std::process::id(), &own_exe, &result_path)
        .spawn()
        .map_err(|error| format!("the deferred cleanup could not start: {error}"))?;
    Ok(result_path)
}

pub fn remove_install_dir(install_dir: &Path) -> Result<DeferredCleanup, String> {
    let install_dir = crate::model::validate_install_path(&install_dir.to_string_lossy())
        .map_err(|_| "install folder is outside the administrator-owned root".to_string())?;
    let removal = remove_install_folder_now(&install_dir);
    if removal.nothing_remains() {
        return Ok(DeferredCleanup::default());
    }
    let mut paths: Vec<PathBuf> = removal
        .files
        .iter()
        .map(|name| install_dir.join(name))
        .collect();
    paths.push(install_dir);
    let result_path = start_worker(&paths, "cleanup.log")
        .map_err(|error| format!("{}; {error}", removal.describe()))?;

    Ok(DeferredCleanup {
        residual_files: cleanup_residuals(&removal.files, own_image_name().as_deref()),
        folder_remaining: removal.folder_remaining,
        result_path: Some(result_path),
    })
}

pub fn remove_after_exit(paths: &[PathBuf]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    start_worker(paths, "data.cleanup.log").map(|_| ())
}

#[cfg(test)]
#[path = "../../tests/cairn-setup/deferred_removal/tests.rs"]
mod tests;
