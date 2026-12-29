// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, ExitCode};

const LINKER: &str = "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER";
const TOOL: &str = "CairnXtask.exe";

pub(crate) fn configure(build: &mut Command) -> Result<(), String> {
    if env::var_os(LINKER).is_some() {
        return Ok(());
    }
    let exe = env::current_exe().map_err(|err| err.to_string())?;
    let path = env::var_os("PATH").unwrap_or_default();
    let search = exe
        .parent()
        .into_iter()
        .map(Path::to_owned)
        .chain(env::split_paths(&path));
    build.env(LINKER, TOOL).env(
        "PATH",
        env::join_paths(search).map_err(|err| err.to_string())?,
    );
    Ok(())
}

pub(crate) fn requested() -> bool {
    env::var_os(LINKER).is_some_and(|value| value == TOOL)
}

fn linker_argument(arg: &str, source: &Path, target: &Path) -> String {
    let (prefix, file) = arg
        .find(':')
        .filter(|_| arg.starts_with(['/', '-']))
        .map_or(("", arg), |i| arg.split_at(i + 1));
    let path = Path::new(file);
    if let Ok(relative) = path.strip_prefix(target) {
        return format!("{prefix}{}", relative.display());
    }
    if path.is_relative() && !file.is_empty() {
        let local = source.join(path);
        let input = prefix.is_empty() && !arg.starts_with(['/', '-']) && local.is_file();
        let option = prefix.trim_start_matches(['/', '-']);
        if input || option.eq_ignore_ascii_case("def:") || option.eq_ignore_ascii_case("libpath:") {
            return format!("{prefix}{}", local.display());
        }
    }
    arg.to_owned()
}

fn run() -> io::Result<()> {
    let mut lld = Command::new("rust-lld.exe");
    lld.args(["-flavor", "link"]);
    let args = env::args().skip(1).collect::<Vec<_>>();
    let target = env::var_os("CARGO_TARGET_DIR")
        .ok_or_else(|| io::Error::other("missing Cargo target directory"))?;
    let target = std::path::absolute(target)?;
    let source = env::current_dir()?;
    lld.current_dir(&target).arg("/PDBSOURCEPATH:.");
    let mut response;
    if let [arg] = args.as_slice()
        && let Some(file) = arg.strip_prefix('@')
    {
        let text = String::from_utf16le(&fs::read(file)?).map_err(io::Error::other)?;
        response = tempfile::NamedTempFile::new()?;
        for line in text.trim_start_matches('\u{feff}').lines() {
            writeln!(
                response,
                "\"{}\"",
                linker_argument(line.trim_matches('"'), &source, &target)
            )?;
        }
        lld.arg(format!("@{}", response.path().display()));
    } else {
        lld.args(
            args.iter()
                .map(|arg| linker_argument(arg, &source, &target)),
        );
    }
    let status = lld.status()?;
    if !status.success() {
        return Err(io::Error::other(format!("rust-lld exited with {status}")));
    }
    Ok(())
}

pub(crate) fn link() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("MSVC link failed: {err}");
            ExitCode::FAILURE
        }
    }
}
