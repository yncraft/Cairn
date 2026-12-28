// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::process::Command;

#[test]
fn cache_budget_and_desktop_matrix_follow_the_change_set() {
    let output = Command::new("pwsh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["-NoProfile", "-Command", r#"
            $ErrorActionPreference = 'Stop'
            $env:CAIRN_COLD_RUN = 'false'
            $env:GITHUB_EVENT_NAME = 'pull_request'
            function Get-Plan([string[]]$files) {
                $entries = @{}
                foreach ($line in & ./changes.ps1 -Paths $files) {
                    $name, $value = $line -split '=', 2
                    $entries[$name] = $value
                }
                $entries
            }
            function Get-Jobs($plan) {
                @($plan.desktop_jobs | ConvertFrom-Json)
            }
            $warm = Get-Plan @('desktop/src/results-table.tsx')
            if ($warm.cache -cne 'warm') { throw 'Source changes must keep the warm budget' }
            $workloads = @($warm.desktop | ConvertFrom-Json)
            if ($workloads.Count -ne 1 -or $workloads[0].stage -cne 'ui') { throw 'Desktop workloads must stay one UI suite' }
            $jobs = Get-Jobs $warm
            if ($jobs.Count -ne 3 -or ($jobs.stage -join ',') -cne 'headless,headless,windows') { throw 'Warm UI matrix mismatch' }
            if (($jobs | Where-Object shard).shard.Count -ne 2 -or (($jobs | Where-Object shard).shard -join ',') -cne '1/2,2/2') { throw 'Warm UI shards mismatch' }
            if (@($jobs | Where-Object lineage -ne 'dev-ui').Count) { throw 'Warm UI lineage mismatch' }
            if (@($jobs | Where-Object publish -ne 'false').Count) { throw 'PR shards must not publish caches' }
            $cold = Get-Plan @('README.md', 'Cargo.lock')
            if ($cold.cache -cne 'cold') { throw 'Cargo.lock must use the cold budget' }
            $coldJobs = Get-Jobs $cold
            if ($coldJobs.Count -ne 1 -or $coldJobs[0].stage -cne 'ui' -or $coldJobs[0].shard) { throw 'Cold UI must stay one suite' }
            if ($coldJobs[0].publish -eq 'false') { throw 'Cold main runs must retain cache publication' }
            $uiOnly = Get-Plan @('desktop/tests/a.test.tsx')
            if ($uiOnly.rust -cne 'false') { throw 'UI-only change must skip Rust suites' }
            $uiJobs = Get-Jobs $uiOnly
            if (($uiJobs.stage -join ',') -cne 'headless,headless,windows,bindings') { throw 'UI-only matrix mismatch' }
            if (($uiJobs | Where-Object stage -eq 'bindings').lineage -cne 'dev-bytecode') { throw 'Bindings lineage mismatch' }
            if ((& ./changes.ps1 -Warmup 'nsh-ui') -cnotcontains 'lineage=dev-ui') { throw 'UI warmup lineage mismatch' }
            if ((& ./changes.ps1 -Warmup 'nsh-bytecode') -cnotcontains 'lineage=dev-bytecode') { throw 'Bytecode warmup lineage mismatch' }
            foreach ($path in 'Cargo.toml', 'crates/cairn-core/Cargo.toml', 'Cargo.lock', 'xtask/nsh.lock', 'desktop/nsh.lock', 'desktop/nsh.json', 'rust-toolchain.toml', 'forge-toolchain.toml', '.cargo/config.toml', 'desktop/.cargo/config.toml') {
                if ((Get-Plan @('README.md', $path)).cache -cne 'cold') { throw "$path must use the cold budget" }
            }
            $env:CAIRN_COLD_RUN = 'true'
            $manual = Get-Plan @('desktop/src/results-table.tsx')
            if ($manual.cache -cne 'cold') { throw 'Manual cold run must use the cold budget' }
            $manualJobs = Get-Jobs $manual
            if ($manualJobs.Count -ne 1 -or $manualJobs[0].stage -cne 'ui') { throw 'Manual cold UI must stay one suite' }
        "#])
        .output()
        .expect("launch CI plan checks");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
