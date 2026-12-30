// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{artifacts, output};
use crate::nsh_bundle;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{env, fs};

fn compile(workspace: &Path, dir: &Path, store: Option<&Path>) -> Result<(), String> {
    let host = crate::nsh_hosts::Host::bindings(workspace)?;
    nsh_bundle::compile(&workspace.join("desktop"), dir, &["App", "Setup"], || {
        let mut command = host.command("nsh")?;
        if let Some(store) = store {
            command.env("FORGE_STORE", store).env("FORGE_OFFLINE", "1");
        }
        Ok(command)
    })
}

pub(crate) fn build(workspace: &Path) -> Result<PathBuf, String> {
    let dir = xtask::target_dir(workspace).join("bundles");
    compile(workspace, &dir, None)?;
    Ok(dir)
}

pub(crate) fn publish(workspace: &Path) -> Result<(), String> {
    let dir = build(workspace)?;
    super::report_store(workspace)?;
    output("directory", &dir.display().to_string())
}

pub(crate) fn with_bundles(
    workspace: &Path,
    consume: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let staging = tempfile::tempdir().map_err(|err| err.to_string())?;
    let dir = staging.path();
    let lock = fs::File::create(dir.join(nsh_bundle::LOCK)).map_err(|err| err.to_string())?;
    lock.lock().map_err(|err| err.to_string())?;
    artifacts::prepare_while(
        move |cancelled| {
            let started = Instant::now();
            let result = match env::var("CAIRN_BUNDLE_ARTIFACT") {
                Ok(name) if !name.is_empty() => {
                    artifacts::receive(workspace, dir, &name, cancelled)
                }
                _ => compile(workspace, dir, Some(&dir.join("store"))),
            };
            drop(lock);
            eprintln!(
                "NSH bundle preparation took {:.2}s",
                started.elapsed().as_secs_f64()
            );
            result
        },
        || consume(dir),
    )
}
