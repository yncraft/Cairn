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
            if (self.windows_smoke || self.all)
                && self.shard.is_some()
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
    pub(super) enum Suite {
        Model,
        Fixture,
        Integration,
        Windows,
    }

    #[derive(Debug)]
    pub(super) struct TestFile {
        pub(super) path: PathBuf,
        pub(super) suite: Suite,
        pub(super) cost: u64,
    }

    fn relative_runtime(name: &str, suite: Suite) -> u64 {
        match (suite, name) {
            (Suite::Windows, "navigation.test.tsx") => 32,
            (Suite::Windows, "tray.test.tsx") => 27,
            (Suite::Windows, "results.test.tsx") => 32,
            (Suite::Windows, "motion.test.tsx") => 22,
            (Suite::Windows, "input.test.tsx") => 41,
            (Suite::Windows, "composition.test.tsx") => 3,
            (Suite::Integration, "result-columns.test.tsx") => 24,
            (Suite::Fixture, "result-name-hints.test.tsx") => 21,
            (Suite::Integration, "result-navigation.test.tsx" | "management-menu.test.tsx") => 17,
            (Suite::Integration, "shortcuts.test.tsx") => 16,
            (Suite::Fixture, "management-dialogs.test.tsx") => 15,
            (Suite::Integration, "tab-strip.test.tsx") => 13,
            (Suite::Integration, "closed-tabs.test.tsx") => 9,
            (Suite::Fixture, "index-settings.test.tsx") => 8,
            (Suite::Fixture, "setup.test.tsx") => 7,
            (Suite::Fixture, "about.test.tsx" | "interaction-states.test.tsx") => 4,
            (Suite::Model, _) => 1,
            _ => 15,
        }
    }

    pub(super) fn plan(
        mut files: Vec<TestFile>,
        shard: Option<super::Shard>,
    ) -> (Vec<TestFile>, Vec<TestFile>) {
        use std::cmp::Reverse;
        files.sort_by_key(|file| (file.suite != Suite::Model, Reverse(file.cost)));
        if let Some(part) = shard {
            files = part.select(files, |file| file.cost);
        }
        files
            .into_iter()
            .partition(|file| file.suite != Suite::Windows)
    }

    pub(super) fn run(args: DesktopTestArgs, workspace: &Path) -> Result<(), String> {
        let desktop = workspace.join("desktop");
        crate::nsh_hosts::prepare(workspace, "rust")?;
        let tests = desktop.join("tests");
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
        let (headless, windows) = plan(files, args.shard);
        if headless.is_empty() && windows.is_empty() {
            return Err("desktop shard has no files".into());
        }
        NshRunner {
            nsh: args.nsh.as_deref().unwrap_or(Path::new("nsh")),
            desktop: &desktop,
            filter: args.filter.as_deref(),
        }
        .run(&headless, &windows, args.shard.is_some())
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
                files.push(TestFile {
                    path,
                    suite,
                    cost: relative_runtime(&name, suite),
                });
            }
        }
        files.sort_by(|left, right| left.path.cmp(&right.path));
        if files.is_empty() {
            return Err(format!("no test files found under {}", dir.display()));
        }
        Ok(files)
    }

    struct NshRunner<'a> {
        nsh: &'a Path,
        desktop: &'a Path,
        filter: Option<&'a str>,
    }

    enum Batch<'a> {
        Headless(&'a [TestFile]),
        Isolated(&'a [TestFile]),
        Window { part: usize, parts: usize },
    }

    impl NshRunner<'_> {
        fn run(
            &self,
            headless: &[TestFile],
            windows: &[TestFile],
            isolated: bool,
        ) -> Result<(), String> {
            let cores = thread::available_parallelism()
                .map_err(|err| format!("determine desktop test parallelism: {err}"))?
                .get();
            let restored = std::env::var_os("CAIRN_RESTORED_UI_STORE").is_some();
            let mut batches =
                headless.chunk_by(|a, b| a.suite == Suite::Model && b.suite == Suite::Model);
            if !restored && let Some(bootstrap) = batches.next() {
                self.run_tests(bootstrap, cores)?;
            }
            let cost = |files: &[TestFile]| files.iter().map(|file| file.cost).sum::<u64>();
            let mut ready: Vec<_> = batches
                .map(|files| (cost(files), Batch::Headless(files)))
                .collect();
            let parts = windows.len();
            let mut native = if windows.is_empty() {
                Vec::new()
            } else if isolated {
                vec![(cost(windows), Batch::Isolated(windows))]
            } else {
                windows
                    .iter()
                    .enumerate()
                    .map(|(index, file)| {
                        (
                            file.cost,
                            Batch::Window {
                                part: index + 1,
                                parts,
                            },
                        )
                    })
                    .collect()
            };
            let workers = cores.min(ready.len() + native.len()).max(1);
            let bootstrap = if !restored && native.len() > 1 {
                native.pop()
            } else {
                None
            };
            let concurrent = if bootstrap.is_some() {
                ready.drain(..(workers - 1).min(ready.len())).collect()
            } else {
                Vec::new()
            };
            ready.extend(native);
            ready.sort_by_key(|job| std::cmp::Reverse(job.0));
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(workers)
                .build()
                .map_err(|err| format!("start desktop test workers: {err}"))?;
            let (initial, remaining) = pool.install(|| {
                rayon::join(
                    || {
                        concurrent
                            .into_par_iter()
                            .try_for_each(|(_, job)| self.launch(job))
                    },
                    || {
                        if let Some((_, job)) = bootstrap {
                            self.launch(job)?;
                        }
                        ready
                            .into_iter()
                            .par_bridge()
                            .try_for_each(|(_, job)| self.launch(job))
                    },
                )
            });
            initial.and(remaining)
        }

        fn launch(&self, batch: Batch<'_>) -> Result<(), String> {
            match batch {
                Batch::Headless(files) => self.run_tests(files, 1),
                Batch::Isolated(files) => files
                    .iter()
                    .try_for_each(|file| self.run_tests(std::slice::from_ref(file), 1)),
                Batch::Window { part, parts } => self.run_windows_part(part, parts),
            }
        }

        fn run_windows_part(&self, part: usize, parts: usize) -> Result<(), String> {
            let mut command = Command::new(std::env::current_exe().map_err(|err| err.to_string())?);
            command
                .args(["test-desktop", "--windows-smoke", "--shard"])
                .arg(format!("{part}/{parts}"))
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
    fn shards_cover_each_file_once() {
        for n in 1..=11 {
            let partitions: Vec<Shard> = (1..=n)
                .map(|i| format!("{i}/{n}").parse().unwrap())
                .collect();
            let files: Vec<_> = (0usize..31).collect();
            let mut assigned: Vec<_> = partitions
                .into_iter()
                .flat_map(|s| s.select(files.clone(), |i| 31 - *i as u64))
                .collect();
            assigned.sort_unstable();
            assert_eq!(assigned, files);
        }
        for invalid in ["0/2", "1/0", "3/2", "2", "2/3/4"] {
            assert!(invalid.parse::<Shard>().is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn headless_bootstraps_a_model_then_runs_the_longest_work_first() {
        use super::windows_runner::{Suite, TestFile, plan};
        use std::path::PathBuf;
        let files = [
            ("tests/model/tiny.test.tsx", Suite::Model, 1),
            ("tests/model/big.test.tsx", Suite::Model, 1),
            ("tests/integration/short.test.tsx", Suite::Integration, 4),
            ("tests/integration/long.test.tsx", Suite::Integration, 9),
            ("tests/about.test.tsx", Suite::Fixture, 15),
        ];
        let schedule = |part| {
            plan(
                files
                    .iter()
                    .map(|&(name, suite, cost)| TestFile {
                        path: PathBuf::from(name),
                        suite,
                        cost,
                    })
                    .collect(),
                part,
            )
            .0
        };
        let ordered = schedule(None);
        let names: Vec<_> = ordered
            .iter()
            .map(|file| file.path.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                "tests/model/tiny.test.tsx",
                "tests/model/big.test.tsx",
                "tests/about.test.tsx",
                "tests/integration/long.test.tsx",
                "tests/integration/short.test.tsx",
            ]
        );
        let costs = ["1/2", "2/2"].map(|part| {
            let assigned = schedule(Some(part.parse().unwrap()));
            assert_eq!(assigned[0].suite, Suite::Model);
            assigned.iter().map(|file| file.cost).sum::<u64>()
        });
        assert_eq!(costs, [16, 14]);
    }
}
