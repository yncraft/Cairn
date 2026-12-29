// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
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
            function Get-Plan([string[]]$files, [string[]]$uiHostRefs) {
                $entries = @{}
                foreach ($line in & ./changes.ps1 -Paths $files -UiHostRefs $uiHostRefs) {
                    $name, $value = $line -split '=', 2
                    $entries[$name] = $value
                }
                $entries
            }
            function Get-Jobs($plan) {
                @($plan.desktop_jobs | ConvertFrom-Json)
            }
            $missing = Get-Plan @('desktop/src/results-table.tsx')
            if ($missing.cache -ne 'warm' -or @(Get-Jobs $missing).Count -ne 1) { throw 'Missing snapshot must not multiply host builds or relax the budget' }
            $warm = Get-Plan @('desktop/src/results-table.tsx') @($env:GITHUB_REF)
            if ($warm.cache -cne 'warm') { throw 'Source changes must keep the warm budget' }
            $jobs = Get-Jobs $warm
            $stages = 'ui,ui,ui'
            if (($jobs.stage -join ',') -cne $stages) { throw 'Warm UI matrix mismatch' }
            if (($jobs.shard -join ',') -cne '1/3,2/3,3/3') { throw 'Warm UI shards mismatch' }
            if (@($jobs | Where-Object lineage -ne 'dev-ui').Count) { throw 'Warm UI lineage mismatch' }
            if (@($jobs | Where-Object publish -ne 'false').Count) { throw 'PR shards must not publish caches' }
            $cold = Get-Plan @('README.md', 'Cargo.lock')
            if ($cold.cache -cne 'cold') { throw 'Cargo.lock must use the cold budget' }
            $coldJobs = Get-Jobs $cold
            if ($coldJobs.Count -ne 1 -or $coldJobs[0].stage -cne 'ui' -or $coldJobs[0].shard) { throw 'Cold UI must stay one suite' }
            if ($coldJobs[0].publish -eq 'false') { throw 'Cold main runs must retain cache publication' }
            $env:GITHUB_BASE_REF = 'main'
            foreach ($scope in 'refs/pull/1/merge', 'refs/heads/main') {
                $cached = Get-Plan @('Cargo.lock') @($scope)
                if (((Get-Jobs $cached).stage -join ',') -cne $stages) { throw 'Cached UI must use the warm shards' }
            }
            $foreign = Get-Plan @('Cargo.lock') @('refs/pull/2/merge')
            if ((Get-Jobs $foreign).stage -cne 'ui') { throw 'Foreign host cache changed the UI plan' }
            $uiOnly = Get-Plan @('desktop/tests/a.test.tsx') @($env:GITHUB_REF)
            if ($uiOnly.rust -cne 'false') { throw 'UI-only change must skip Rust suites' }
            $uiJobs = Get-Jobs $uiOnly
            if (($uiJobs.stage -join ',') -cne "$stages,bindings") { throw 'UI-only matrix mismatch' }
            if (($uiJobs | Where-Object stage -eq 'bindings').lineage -cne 'dev-bytecode') { throw 'Bindings lineage mismatch' }
            if ((& ./changes.ps1 -Warmup 'nsh-ui') -cnotcontains 'lineage=dev-ui') { throw 'UI warmup lineage mismatch' }
            $bytecode = & ./changes.ps1 -Warmup 'nsh-bytecode'
            if ($bytecode -cnotcontains 'lineage=dev-bytecode' -or $bytecode -cnotcontains 'install_nsh=true') { throw 'Bytecode warmup requires NSH and the bindings snapshot' }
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
            foreach ($path in 'Cargo.toml', 'crates/cairn-core/Cargo.toml', 'crates/cairn-native/src/lib.rs', 'desktop/ext/nsh-icon/src/lib.rs', 'desktop/locales/en-US.ftl', 'assets/illustrations/catalog-dark.svg', 'assets/fonts/NotoSerifSC-Regular.ttf', 'Cargo.lock', 'xtask/nsh.lock', 'desktop/nsh.lock', 'desktop/nsh.json', 'rust-toolchain.toml', 'forge-toolchain.toml', '.cargo/config.toml', 'desktop/.cargo/config.toml', 'xtask/src/nsh_hosts.rs') {
                if ((Get-Plan @('README.md', $path)).cache -cne 'cold') { throw "$path must use the cold budget" }
            }
            $env:CAIRN_COLD_RUN = 'true'
            $manual = Get-Plan @('desktop/src/results-table.tsx')
            if ($manual.cache -cne 'cold') { throw 'Manual cold run must use the cold budget' }
            $manualJobs = Get-Jobs $manual
            if ($manualJobs.Count -ne 1 -or $manualJobs[0].stage -cne 'ui') { throw 'Manual cold UI must stay one suite' }
            $env:GITHUB_REF = 'refs/heads/main'
            $env:GITHUB_EVENT_NAME = 'push'
            $env:CAIRN_COLD_RUN = 'false'
            $env:CAIRN_REFERENCE_RUN = 'true'
            $log = Get-Plan @('CHANGELOG.md')
            if ($log.coordinate -ne 'true' -or $log.rust -ne 'false' -or (Get-Jobs $log)) { throw 'Changelog should coordinate without native builds' }
            $release = Get-Plan @('desktop/nsh.json', 'CHANGELOG.md')
            if ($release.coordinate -ne 'true' -or $release.rust -ne 'true' -or (Get-Jobs $release).stage -ne 'ui') { throw 'Release must follow native verification' }
            if ((Get-Plan @('Cargo.lock')).coordinate -ne 'false') { throw 'Unrelated build triggered release' }
            $push = @{}
            foreach ($line in & ./changes.ps1) {
                $name, $value = $line -split '=', 2
                $push[$name] = $value
            }
            if ($push.cache -cne 'cold' -or $push.rust -cne 'true') { throw 'Main push must use the cold budget and full suite' }
            $pushJobs = Get-Jobs $push
            if ($pushJobs.Count -ne 1 -or $pushJobs[0].stage -cne 'ui') { throw 'Main push UI must stay one suite' }
        "#])
        .output()
        .expect("launch CI plan checks");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn ci_timing_uses_run_commits_and_reads_all_job_pages() {
    let dir = tempfile::tempdir().expect("temp dir");
    let write = |name: &str, body: &str| fs::write(dir.path().join(name), body).expect(name);
    write(
        "jobs.json",
        r#"[{"total_count":4,"jobs":[
            {"name":"job-1","labels":["windows-latest"],"status":"completed","conclusion":"success","created_at":"2026-01-01T00:00:01Z","started_at":"2026-01-01T00:00:01Z","completed_at":"2026-01-01T00:00:03Z","steps":[]},
            {"name":"job-2","labels":["windows-latest"],"status":"completed","conclusion":"success","created_at":"2026-01-01T00:00:01Z","started_at":"2026-01-01T00:00:01Z","completed_at":"2026-01-01T00:00:04Z","steps":[]}]},
          {"total_count":4,"jobs":[
            {"name":"job-3","labels":["windows-latest"],"status":"completed","conclusion":"success","created_at":"2026-01-01T00:00:01Z","started_at":"2026-01-01T00:00:01Z","completed_at":"2026-01-01T00:00:05Z","steps":[]},
            {"name":"job-4","labels":["windows-latest"],"status":"completed","conclusion":"success","created_at":"2026-01-01T00:00:01Z","started_at":"2026-01-01T00:00:01Z","completed_at":"2026-01-01T00:00:06Z","steps":[]}]}]"#,
    );
    let write_run = |id: u32, event: &str, sha: &str, pull: &str| {
        let body = format!(
            r#"[{{"id":{id},"run_number":{id},"run_attempt":1,"path":".github/workflows/ci.yml","status":"completed","conclusion":"success","event":"{event}","head_branch":"feature","head_sha":"{sha}","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:10Z","run_started_at":"2026-01-01T00:00:00Z","pull_requests":{pull}}}]"#
        );
        write(&format!("run-{id}.json"), &body);
    };
    write_run(
        201,
        "pull_request",
        "201abc",
        r#"[{"number":1,"base":{"sha":"base201"},"head":{"sha":"live201"}}]"#,
    );
    write(
        "compare-base201-201abc.json",
        r#"{"count":1,"files":["README.md"]}"#,
    );
    write_run(
        202,
        "pull_request",
        "202abc",
        r#"[{"number":2,"base":{"sha":"base202"},"head":{"sha":"live202"}}]"#,
    );
    write(
        "compare-base202-202abc.json",
        r#"{"count":1,"files":["crates/cairn-native/src/lib.rs"]}"#,
    );
    write_run(203, "merge_group", "203abc", "[]");
    write("gitcommit-203abc.json", r#"["203def"]"#);
    write(
        "compare-203def-203abc.json",
        r#"{"count":2,"files":["README.md","xtask/src/nsh_hosts.rs"]}"#,
    );
    write_run(204, "push", "204abc", "[]");
    write_run(
        205,
        "workflow_dispatch",
        "205abc",
        r#"[{"number":205,"base":{"sha":"base205"},"head":{"sha":"live205"}}]"#,
    );
    write_run(
        206,
        "pull_request",
        "206abc",
        r#"[{"number":206,"base":{"sha":"base206"},"head":{"sha":"live206"}}]"#,
    );
    let many = format!("[{}]", vec![r#""README.md""#; 300].join(","));
    write(
        "compare-base206-206abc.json",
        &format!(r#"{{"count":300,"files":{many}}}"#),
    );
    write_run(
        207,
        "pull_request",
        "207abc",
        r#"[{"number":207,"base":{"sha":"base207"},"head":{"sha":"live207"}}]"#,
    );
    write(
        "compare-base207-207abc.json",
        &format!(r#"{{"count":150,"files":{many}}}"#),
    );

    let wrapper = r#"
function gh {
    param([Parameter(ValueFromRemainingArguments=$true)][string[]]$GhArgs)
    $global:LASTEXITCODE = 0
    if ($GhArgs[0] -ne 'api') { throw "unexpected gh invocation: $($GhArgs -join ' ')" }
    $path = $GhArgs[1]
    if ($path -match 'actions/runs/(?<id>\d+)/attempts/\d+/jobs\?per_page=100$') { Get-Content -Raw (Join-Path $env:FIXTURE_DIR 'jobs.json'); return }
    if ($path -match 'actions/runs/(?<id>\d+)$') { Get-Content -Raw (Join-Path $env:FIXTURE_DIR "run-$($Matches.id).json"); return }
    if ($path -match 'compare/(?<base>[^.]+)\.\.\.(?<head>[^.]+)$') { Get-Content -Raw (Join-Path $env:FIXTURE_DIR "compare-$($Matches.base)-$($Matches.head).json"); return }
    if ($path -match 'git/commits/(?<sha>[0-9a-f]+)$') { Get-Content -Raw (Join-Path $env:FIXTURE_DIR "gitcommit-$($Matches.sha).json"); return }
    throw "unexpected gh api path: $path"
}
& ./ci-timing.ps1 -RunId $env:RUN_ID
exit $LASTEXITCODE
"#;
    let run_case = |id: u32| -> String {
        let output = Command::new("pwsh")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("FIXTURE_DIR", dir.path())
            .env("RUN_ID", id.to_string())
            .args(["-NoProfile", "-Command", wrapper])
            .output()
            .expect("launch ci-timing fixture");
        assert!(
            output.status.success(),
            "run {id} failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };

    let warm = run_case(201);
    assert!(warm.contains("CI #201 attempt 1 201abc warm"), "{warm}");
    assert!(warm.contains("/120 s"), "{warm}");
    assert!(warm.contains("4 jobs"), "{warm}");

    for (id, sha) in [
        (202, "202abc"),
        (203, "203abc"),
        (204, "204abc"),
        (206, "206abc"),
    ] {
        let text = run_case(id);
        assert!(
            text.contains(&format!("CI #{id} attempt 1 {sha} cold")),
            "{text}"
        );
        assert!(text.contains("/420 s"), "{text}");
        assert!(text.contains("4 jobs"), "{text}");
    }

    let manual = run_case(205);
    assert!(manual.contains("CI #205 attempt 1 205abc warm"), "{manual}");
    assert!(manual.contains("/120 s"), "{manual}");

    let renamed = run_case(207);
    assert!(
        renamed.contains("CI #207 attempt 1 207abc warm"),
        "{renamed}"
    );
    assert!(renamed.contains("/120 s"), "{renamed}");
}
