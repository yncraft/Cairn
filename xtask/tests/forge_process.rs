// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::process::Command;

#[test]
fn only_the_workload_uses_remote_store_capacity() {
    let output = Command::new("pwsh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("DOTNET_PROCESSOR_COUNT", "4")
        .env("FORGE_STORE", "tools")
        .env("CAIRN_TASK_STORE", "native")
        .env("FORGE_STORE_S3_BUCKET", "test-bucket")
        .env("FORGE_STORE_S3_READ_ONLY", "true")
        .env_remove("FORGE_JOBS")
        .env_remove("CARGO_BUILD_JOBS")
        .env_remove("FORGE_POWER")
        .args(["-NoProfile", "-Command", r#"
            $ErrorActionPreference = 'Stop'
            $bootstrap = & ./forge-process.ps1 -Bootstrap forge
            if (@($bootstrap.Environment.Keys) -like 'FORGE_STORE_S3_*') { throw 'Remote bootstrap' }
            $task = & ./forge-process.ps1 -Task CairnXtask
            if ($bootstrap.Environment.FORGE_STORE -ne 'tools') { throw 'Bootstrap lost its store' }
            if ($task.Environment.FORGE_STORE -ne 'native') { throw 'Host build could evict bootstrap units' }
            if ($task.Environment.FORGE_STORE_S3_READ_ONLY -ne 'true') { throw 'Read policy lost' }
            if ([int]$task.Environment.FORGE_JOBS -le 4) { throw 'No room for blocking transfers' }
            $env:CARGO_BUILD_JOBS = '2'
            $limited = & ./forge-process.ps1 -Task CairnXtask
            if ($limited.Environment.FORGE_JOBS) { throw 'Replaced caller job limit' }
            Remove-Item Env:CARGO_BUILD_JOBS, Env:FORGE_STORE_S3_BUCKET, Env:CAIRN_TASK_STORE
            $local = & ./forge-process.ps1 -Task CairnXtask
            if ($local.Environment.FORGE_STORE -ne 'tools') { throw 'Changed the shared local store' }
            if ($local.Environment.FORGE_JOBS) { throw 'Changed local scheduling' }
        "#])
        .output().expect("launch Forge process policy probe");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cache_budget_and_desktop_matrix_follow_the_change_set() {
    let output = Command::new("pwsh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["-NoProfile", "-Command", r#"
            $ErrorActionPreference = 'Stop'
            $env:CAIRN_COLD_RUN = 'false'
            $env:GITHUB_EVENT_NAME = 'pull_request'
            $env:GITHUB_REF = 'refs/pull/1/merge'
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
            $env:GITHUB_REF = 'refs/heads/main'
            $env:GITHUB_EVENT_NAME = 'workflow_dispatch'
            $env:CAIRN_REFERENCE_RUN = 'true'
            $main = Get-Plan @('desktop/src/results-table.tsx')
            $mainJobs = Get-Jobs $main
            if ($mainJobs.Count -ne 1 -or $mainJobs[0].stage -cne 'ui' -or $mainJobs[0].publish -eq 'false') { throw 'Main UI must publish as one suite' }
            $mainTests = @($main.tests | ConvertFrom-Json)
            if (@($mainTests | Where-Object { $_.inventory -or $_.wrapper }).Count -ne 2) { throw 'Main must run reference checks' }
            $env:GITHUB_REF = 'refs/pull/1/merge'
            $env:GITHUB_EVENT_NAME = 'pull_request'
            $env:CAIRN_REFERENCE_RUN = 'false'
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
