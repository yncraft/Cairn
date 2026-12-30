// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use crate::nsh_bundle::pin_lock;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

const REQUEST: &str = "CAIRN_NSH_CARGO";

const INPUT: &str = "CAIRN_NSH_HOST_INPUT";
const CARGO_INPUT: &str = "CARGO_CAIRN_HOST_INPUT";

pub(crate) struct Host {
    input: OsString,
    role: OsString,
}

impl Host {
    fn prepare(root: &Path, project: &str, role: OsString) -> Result<Self, String> {
        pin_lock(root, project)?;
        let input = match std::env::var_os(INPUT) {
            Some(inherited) => inherited,
            None => {
                let output = Command::new("pwsh")
                    .args(["-NoProfile", "-File"])
                    .arg(root.join("xtask/native-input.ps1"))
                    .output()
                    .map_err(|e| format!("read NSH inputs: {e}"))?;
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr).into_owned());
                }
                String::from_utf8_lossy(&output.stdout).trim().into()
            }
        };
        Ok(Self { input, role })
    }

    #[cfg(feature = "desktop-tests")]
    pub(crate) fn tests(root: &Path) -> Result<Self, String> {
        Self::prepare(root, "rust", "test".into())
    }

    pub(crate) fn bindings(root: &Path) -> Result<Self, String> {
        let targets = xtask::target_dir(root).join("bindings");
        Self::prepare(root, "rust-describe", targets.into_os_string())
    }

    pub(crate) fn command(&self, cli: impl AsRef<OsStr>) -> Result<Command, String> {
        let mut command = Command::new(cli);
        command
            .env("CARGO", std::env::current_exe().map_err(|e| e.to_string())?)
            .env(CARGO_INPUT, &self.input)
            .env(REQUEST, &self.role)
            .env_remove("CARGO_TARGET_DIR");
        if self.role != "test" {
            command
                .env_remove("RUSTC_WRAPPER")
                .env_remove("RUSTC_WORKSPACE_WRAPPER");
        }
        Ok(command)
    }

    #[cfg(feature = "desktop-tests")]
    pub(crate) fn window_test(&self) -> Result<Command, String> {
        let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        command
            .env(INPUT, &self.input)
            .args(["test-desktop", "--window-file"]);
        Ok(command)
    }
}

fn checked_bindings(workspace: &Path) -> Result<Host, String> {
    let desktop = workspace.join("desktop");
    let host = Host::bindings(workspace)?;
    crate::run(host.command("nsh")?.current_dir(&desktop).arg("check"))?;
    let read = |path: std::path::PathBuf| {
        std::fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))
    };
    for module in ["cairn-native", "nsh-icon"] {
        let record = desktop.join("ext").join(module).join("nsh-api");
        let file = format!("{module}.d.ts");
        if !record.join("since.txt").is_file()
            || read(record.join("types").join(&file))?
                != read(desktop.join(".nsh/types").join(&file))?
        {
            return Err(format!(
                "Refresh {module} with nsh compat record desktop/ext/{module}"
            ));
        }
    }
    Ok(host)
}

pub(crate) fn check(workspace: &Path) -> Result<(), String> {
    checked_bindings(workspace).map(drop)
}

pub(crate) fn publish(workspace: &Path, args: Vec<OsString>) -> Result<(), String> {
    crate::run(
        checked_bindings(workspace)?
            .command("nsh")?
            .current_dir(workspace.join("desktop"))
            .arg("publish")
            .args(args),
    )
}

pub(crate) fn run_cargo_request() -> Option<std::process::ExitCode> {
    use std::process::ExitCode;
    let role = std::env::var_os(REQUEST)?;
    Some(match dispatch(&role) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("NSH build failed: {err}");
            ExitCode::FAILURE
        }
    })
}

fn dispatch(role: &std::ffi::OsStr) -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut forge = Command::new("forge");
    forge
        .env_remove(REQUEST)
        .env_remove(CARGO_INPUT)
        .env("CARGO", "forge");
    crate::forge_env::configure_dev(&mut forge)?;
    match args.first().and_then(|arg| arg.to_str()) {
        Some("check") if Path::new(role).is_absolute() => {
            forge.args(crate::forge::store_option());
            forge.env("CARGO_TARGET_DIR", Path::new(role));
            if let Some((workspace, unified)) = unified_extension_check(&args)? {
                forge.current_dir(workspace).args(unified);
            } else {
                forge.args(&args).arg("--locked");
            }
        }
        Some("build") => {
            forge
                .args(&args)
                .arg("--locked")
                .args(crate::forge::store_option());
            if role == "test" {
                for package in companions(&args) {
                    forge.arg("-p").arg(package);
                }
            }
        }
        _ => {
            forge.args(&args);
        }
    }
    crate::run(&mut forge)
}

fn unified_extension_check(
    args: &[std::ffi::OsString],
) -> Result<Option<(std::path::PathBuf, Vec<std::ffi::OsString>)>, String> {
    let Some(pos) = args.iter().position(|arg| arg == "--manifest-path") else {
        return Ok(None);
    };
    let Some(manifest) = args.get(pos + 1).map(Path::new) else {
        return Ok(None);
    };
    let Some(ext_root) = manifest.parent().and_then(Path::parent) else {
        return Ok(None);
    };
    if ext_root.file_name() != Some(std::ffi::OsStr::new("ext")) {
        return Ok(None);
    }
    let Some(workspace) = ext_root.parent().and_then(Path::parent) else {
        return Ok(None);
    };
    if !workspace.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let mut packages = Vec::new();
    for entry in std::fs::read_dir(ext_root).map_err(|e| format!("{}: {e}", ext_root.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", ext_root.display()))?;
        let cargo_toml = entry.path().join("Cargo.toml");
        if !cargo_toml.is_file() {
            continue;
        }
        let text = std::fs::read_to_string(&cargo_toml)
            .map_err(|e| format!("{}: {e}", cargo_toml.display()))?;
        let table: toml::Table = text
            .parse()
            .map_err(|e| format!("{}: {e}", cargo_toml.display()))?;
        if let Some(name) = table
            .get("package")
            .and_then(toml::Value::as_table)
            .and_then(|pkg| pkg.get("name"))
            .and_then(toml::Value::as_str)
        {
            packages.push(name.to_owned());
        }
    }
    if packages.is_empty() {
        return Ok(None);
    }
    packages.sort();
    let mut rewritten = Vec::with_capacity(args.len() + packages.len() * 2 + 1);
    let mut idx = 0;
    while idx < args.len() {
        if idx == pos {
            idx += 2;
            continue;
        }
        rewritten.push(args[idx].clone());
        idx += 1;
    }
    rewritten.push("--locked".into());
    for package in packages {
        rewritten.push("-p".into());
        rewritten.push(package.into());
    }
    Ok(Some((workspace.to_path_buf(), rewritten)))
}

fn companions(args: &[std::ffi::OsString]) -> Vec<String> {
    let package = args
        .windows(2)
        .find(|pair| pair[0] == "-p")
        .and_then(|pair| pair[1].to_str());
    let Some(name) = package.filter(|name| args[0] == "build" && name.starts_with("nsh-app-"))
    else {
        return Vec::new();
    };
    let targets = ["describe", "test", "windows-host"];
    for target in targets {
        if let Some(prefix) = name.strip_suffix(&format!("-{target}")) {
            return targets
                .iter()
                .copied()
                .filter(|other| *other != target)
                .map(|other| format!("{prefix}-{other}"))
                .collect();
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    #[test]
    fn preparation_uses_the_current_checkout_lock_across_version_changes() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        std::fs::create_dir(root.join("xtask")).unwrap();
        for lock in ["before", "after"] {
            std::fs::write(root.join("xtask/nsh.lock"), lock).unwrap();
            for project in ["rust", "rust-describe"] {
                super::pin_lock(root, project).unwrap();
                let file = root.join("desktop/.nsh").join(project).join("Cargo.lock");
                assert_eq!(std::fs::read_to_string(file).unwrap(), lock);
            }
        }
    }

    #[test]
    fn shared_hosts_keep_one_feature_graph_for_every_nsh_request() {
        let select = |command: &str| {
            let args: Vec<_> = command.split_whitespace().map(Into::into).collect();
            super::companions(&args)
        };
        for target in ["test", "describe", "windows-host"] {
            let package = format!("nsh-app-x-abc-{target}");
            let mut packages = select(&format!("build --manifest-path Cargo.toml -p {package}"));
            packages.push(package);
            packages.sort();
            assert_eq!(
                packages,
                [
                    "nsh-app-x-abc-describe",
                    "nsh-app-x-abc-test",
                    "nsh-app-x-abc-windows-host"
                ]
            );
        }
        assert_eq!(
            select("build -p nsh-app-x-describe"),
            ["nsh-app-x-test", "nsh-app-x-windows-host"]
        );
        assert_eq!(
            select("build -p nsh-app-x-test"),
            ["nsh-app-x-describe", "nsh-app-x-windows-host"]
        );
        assert_eq!(
            select("build -p nsh-app-x-windows-host"),
            ["nsh-app-x-describe", "nsh-app-x-test"]
        );
        for command in [
            "tree -p nsh-app-x-describe",
            "metadata --format-version 1",
            "build -p another-describe",
        ] {
            assert!(select(command).is_empty());
        }
    }

    #[test]
    fn extension_checks_unify_into_one_workspace_feature_graph() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let mut invocations = Vec::new();
        for ext in ["cairn-maintenance", "cairn-native", "nsh-icon"] {
            let manifest = root.join("desktop/ext").join(ext).join("Cargo.toml");
            let args: Vec<std::ffi::OsString> = vec![
                "check".into(),
                "--manifest-path".into(),
                manifest.into_os_string(),
                "--all-targets".into(),
            ];
            let (dir, rewritten) = super::unified_extension_check(&args)
                .unwrap()
                .expect("desktop extension check should unify");
            assert_eq!(dir, root);
            invocations.push(rewritten);
        }
        assert_eq!(invocations[0], invocations[1]);
        assert_eq!(invocations[1], invocations[2]);
        let rendered: Vec<_> = invocations[0]
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            rendered,
            vec![
                "check",
                "--all-targets",
                "--locked",
                "-p",
                "cairn-maintenance",
                "-p",
                "cairn-native",
                "-p",
                "nsh-icon",
            ]
        );
    }
}
