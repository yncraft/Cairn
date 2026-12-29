// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Each NSH host must finish its first link before other processes open the same executable.

use crate::ci::Shard;
use clap::Args;
use std::path::{Path, PathBuf};

#[derive(Debug, Args, Default)]
pub(crate) struct DesktopTestArgs {
    /// Run model tests, fixtures and synthetic integrations without opening windows
    #[arg(long, conflicts_with_all = ["integration", "windows_smoke", "all"])]
    headless: bool,
    /// Run integration tests against an isolated synthetic Cairn IPC pipe
    #[arg(long, default_value_t = false)]
    integration: bool,
    /// Run Win32 smoke tests with the native window host off screen
    #[arg(long, default_value_t = false)]
    windows_smoke: bool,
    /// Run a single file from tests/windows on its own desktop
    #[arg(long, conflicts_with_all = ["headless", "integration", "windows_smoke", "all", "shard"])]
    window_file: Option<std::ffi::OsString>,
    /// Run headless fixtures, headless integration tests, and Win32 smoke tests
    #[arg(long, default_value_t = false)]
    all: bool,
    /// Run one deterministic partition of the selected files (I/N, starting at one)
    #[arg(long, value_name = "I/N")]
    shard: Option<Shard>,
    /// Forward --filter to `nsh test`
    #[arg(long, value_name = "PATTERN")]
    filter: Option<String>,
    /// Path to `nsh.exe` (defaults to `nsh` on PATH)
    #[arg(long, value_name = "PATH")]
    nsh: Option<PathBuf>,
}

impl DesktopTestArgs {
    pub(crate) fn all(shard: Option<Shard>) -> Self {
        Self {
            all: true,
            shard,
            ..Self::default()
        }
    }

    pub(crate) fn run(self, workspace: &Path) -> Result<(), String> {
        #[cfg(not(windows))]
        {
            let _ = (self, workspace);
            Err("desktop tests require Windows".into())
        }
        #[cfg(windows)]
        {
            if self.window_file.is_some()
                && let Some(status) = test_desktop::run_isolated()
                    .map_err(|err| format!("start Win32 test desktop: {err}"))?
            {
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!("Win32 test desktop exited with {status}"))
                };
            }
            windows_runner::run(self, workspace)
        }
    }
}

#[cfg(windows)]
mod windows_runner {
    use super::DesktopTestArgs;
    use super::synthetic_pipe::SyntheticPipe;
    use rayon::prelude::*;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::thread;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Suite {
        Model,
        Fixture,
        Integration,
        Windows,
    }

    #[derive(Debug)]
    struct TestFile {
        path: PathBuf,
        suite: Suite,
    }

    pub(super) fn run(args: DesktopTestArgs, workspace: &Path) -> Result<(), String> {
        let desktop = workspace.join("desktop");
        crate::nsh_hosts::prepare(workspace, "rust")?;
        let tests = desktop.join("tests");
        let runner = NshRunner {
            nsh: args.nsh.as_deref().unwrap_or(Path::new("nsh")),
            desktop: &desktop,
            filter: args.filter.as_deref(),
        };
        if let Some(name) = args.window_file {
            let file = collect_test_files(&tests.join("windows"), Suite::Windows)?
                .into_iter()
                .find(|file| file.path.file_name() == Some(name.as_os_str()))
                .ok_or_else(|| format!("unknown Win32 test file: {}", name.to_string_lossy()))?;
            return runner.run_tests(&[file], 1);
        }
        let mut files = Vec::new();
        let fixtures = args.all || (!args.integration && !args.windows_smoke);
        if fixtures {
            files.extend(collect_test_files(&tests.join("model"), Suite::Model)?);
        }
        if args.all || args.headless || args.integration {
            files.extend(collect_test_files(
                &tests.join("integration"),
                Suite::Integration,
            )?);
        }
        if fixtures {
            files.extend(collect_test_files(&tests, Suite::Fixture)?);
        }

        if args.all || args.windows_smoke {
            files.extend(collect_test_files(&tests.join("windows"), Suite::Windows)?);
        }
        if let Some(shard) = args.shard {
            files = shard.select(files);
        }
        let (headless, windows): (Vec<_>, Vec<_>) = files
            .into_iter()
            .partition(|file| file.suite != Suite::Windows);
        if headless.is_empty() && windows.is_empty() {
            return Err("desktop shard has no files".into());
        }
        runner.run(&headless, &windows)
    }

    fn collect_test_files(dir: &Path, suite: Suite) -> Result<Vec<TestFile>, String> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))? {
            let entry = entry.map_err(|err| format!("{}: {err}", dir.display()))?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".test.ts") || name.ends_with(".test.tsx") {
                files.push(TestFile { path, suite });
            }
        }
        files.sort_by(|left, right| left.path.cmp(&right.path));
        if files.is_empty() {
            return Err(format!("no test files found under {}", dir.display()));
        }
        Ok(files)
    }

    fn parallel<T: Sync>(
        cores: usize,
        jobs: &[T],
        run: impl Fn(&T) -> Result<(), String> + Sync + Send,
    ) -> Result<(), String> {
        if jobs.is_empty() {
            return Ok(());
        }
        rayon::ThreadPoolBuilder::new()
            .num_threads(cores.min(jobs.len()))
            .build()
            .map_err(|err| format!("start desktop test workers: {err}"))?
            .install(|| jobs.iter().par_bridge().try_for_each(run))
    }

    struct NshRunner<'a> {
        nsh: &'a Path,
        desktop: &'a Path,
        filter: Option<&'a str>,
    }

    impl NshRunner<'_> {
        fn run(&self, headless: &[TestFile], windows: &[TestFile]) -> Result<(), String> {
            let cores = thread::available_parallelism()
                .map_err(|err| format!("determine desktop test parallelism: {err}"))?
                .get();
            let restored = std::env::var_os("CAIRN_RESTORED_UI_STORE").is_some();
            let mut batches =
                headless.chunk_by(|a, b| a.suite == Suite::Model && b.suite == Suite::Model);
            if !restored && let Some(bootstrap) = batches.next() {
                self.run_tests(bootstrap, cores)?;
            }
            let batches: Vec<_> = batches.collect();
            let run_headless = || parallel(cores, &batches, |files| self.run_tests(files, 1));
            let run_windows = || {
                let files = match windows.split_first() {
                    Some((first, rest)) if !restored => {
                        self.run_window(first)?;
                        rest
                    }
                    _ => windows,
                };
                parallel(cores, files, |file| self.run_window(file))
            };
            thread::scope(|scope| {
                let native = scope.spawn(run_windows);
                let result = run_headless();
                native
                    .join()
                    .expect("Win32 coordinator panicked")
                    .and(result)
            })
        }

        fn run_window(&self, file: &TestFile) -> Result<(), String> {
            let mut command = Command::new(std::env::current_exe().map_err(|err| err.to_string())?);
            command
                .args(["test-desktop", "--window-file"])
                .arg(file.path.file_name().expect("collected file has a name"))
                .arg("--nsh")
                .arg(self.nsh);
            if let Some(filter) = self.filter {
                command.arg("--filter").arg(filter);
            }
            crate::run(&mut command)
        }

        fn run_tests(&self, tests: &[TestFile], jobs: usize) -> Result<(), String> {
            let started = std::time::Instant::now();
            let test = &tests[0];
            let path = &test.path;
            let pipe = match test.suite {
                Suite::Model | Suite::Fixture => None,
                Suite::Integration | Suite::Windows => Some(SyntheticPipe::start()?),
            };
            let mut command = Command::new(self.nsh);
            command
                .current_dir(self.desktop)
                .arg("test")
                .args(tests.iter().map(|file| &file.path))
                .stdin(Stdio::null())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
            crate::nsh_hosts::configure_tests(&mut command)?;
            if matches!(test.suite, Suite::Windows) {
                command.args(["--target", "windows", "--headless"]);
            } else if tests.len() > 1 {
                command.arg("--jobs").arg(jobs.to_string());
            }
            if let Some(filter) = self.filter {
                command.args(["--filter", filter]);
            }
            if let Some(service) = &pipe {
                command.env("CAIRN_TEST_PIPE", service.name());
            } else {
                command.env_remove("CAIRN_TEST_PIPE");
            }
            let status = command.status().map_err(|err| {
                format!("run {} test {}: {err}", self.nsh.display(), path.display())
            })?;
            if std::env::var_os("CAIRN_TIMINGS").is_some()
                || std::env::var_os("GITHUB_ACTIONS").is_some()
            {
                eprintln!(
                    "NSH {} {:.2}s",
                    tests
                        .iter()
                        .map(|file| file
                            .path
                            .strip_prefix(self.desktop)
                            .unwrap_or(&file.path)
                            .display()
                            .to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    started.elapsed().as_secs_f64()
                );
            }
            if status.success() {
                Ok(())
            } else {
                Err(format!("nsh test {} failed with {status}", path.display()))
            }
        }
    }
}

#[cfg(windows)]
mod synthetic_pipe;

#[cfg(test)]
mod tests {
    use super::Shard;
    #[test]
    fn shards_preserve_every_suite_and_distribute_its_files_evenly() {
        let files: Vec<_> = [2, 7, 4, 8]
            .into_iter()
            .enumerate()
            .flat_map(|(suite, count)| (0..count).map(move |file| (suite, file)))
            .collect();
        for total in 1..=files.len() {
            let mut assigned = Vec::new();
            for index in 1..=total {
                let shard: Shard = format!("{index}/{total}").parse().unwrap();
                let part = shard.select(files.clone());
                assert!(!part.is_empty());
                assert!(part.is_sorted());
                for suite in 0..4 {
                    let count = |items: &[(usize, usize)]| {
                        items.iter().filter(|(s, _)| *s == suite).count()
                    };
                    assert!(count(&part) <= count(&files).div_ceil(total));
                }
                assigned.extend(part);
            }
            assigned.sort_unstable();
            assert_eq!(assigned, files);
        }
    }

    #[test]
    fn rejects_invalid_partitions() {
        for invalid in ["0/2", "1/0", "3/2", "2", "2/3/4"] {
            assert!(invalid.parse::<Shard>().is_err());
        }
    }
}
