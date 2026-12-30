// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::path::Path;
use std::process::Command;

pub const DIRECTORY: &str = "CAIRN_NSH_BUNDLES";
pub const LOCK: &str = "bundle.lock";

pub fn pin_lock(root: &Path, project: &str) -> Result<(), String> {
    let workspace = root.join("desktop/.nsh").join(project);
    let lock = workspace.join("Cargo.lock");
    let source = root.join("xtask/nsh.lock");
    let pinned = std::fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    if std::fs::read(&lock).is_ok_and(|current| current == pinned) {
        return Ok(());
    }
    std::fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
    std::fs::write(&lock, pinned).map_err(|e| format!("pin {}: {e}", lock.display()))
}

pub fn compile(
    desktop: &Path,
    out: &Path,
    entries: &[&str],
    command: impl Fn() -> Result<Command, String>,
) -> Result<(), String> {
    let cli = Command::new("nsh")
        .arg("--version")
        .output()
        .map_err(|err| format!("nsh --version: {err}"))?;
    if !cli.status.success()
        || String::from_utf8_lossy(&cli.stdout)
            .split_whitespace()
            .nth(1)
            != Some("0.11.1")
    {
        return Err("install NSH 0.11.1 to match the embedded QuickJS runtime".into());
    }
    for entry in entries {
        let source = format!("{entry}.tsx");
        let status = command()?
            .current_dir(desktop)
            .arg("build")
            .arg(&source)
            .arg("--release")
            .arg("--out")
            .arg(out.join(entry))
            .status()
            .map_err(|err| format!("nsh build {source}: {err}"))?;
        if !status.success() {
            return Err(format!("nsh build {source} exited with {status}"));
        }
        if *entry == "Setup" {
            let bundle = out.join(entry).join("bundle.js");
            let code = std::fs::read_to_string(&bundle)
                .map_err(|e| format!("read {}: {e}", bundle.display()))?;
            check_setup_bundle(&code)?;
        }
    }
    Ok(())
}

fn check_setup_bundle(code: &str) -> Result<(), String> {
    if code.contains(r#""cairn-native""#) {
        return Err(
            "Setup.tsx bundles cairn-native, which the maintenance host does not register".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_bundle_excludes_the_search_extension_after_tree_shaking() {
        let setup = r#"import{Setup as e}from"cairn-maintenance";"#;
        let desktop = r#"import{DesktopShell as t}from"cairn-native";"#;
        check_setup_bundle(setup).expect("maintenance extension is registered");
        let error = check_setup_bundle(&format!("{setup}{desktop}"))
            .expect_err("a surviving search import would prevent startup");
        assert!(error.contains("cairn-native"), "{error}");
    }
}
