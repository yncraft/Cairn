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
        .env("CAIRN_RESTORED_UI_STORE", "native")
        .env("FORGE_STORE_S3_BUCKET", "test-bucket")
        .env("FORGE_STORE_S3_READ_ONLY", "true")
        .env_remove("FORGE_JOBS")
        .env_remove("CARGO_BUILD_JOBS")
        .env_remove("FORGE_POWER")
        .args(["-NoProfile", "-Command", r#"
            $ErrorActionPreference = 'Stop'
            $bootstrap = & ./forge-process.ps1 -Bootstrap forge -TargetDir tools
            if (@($bootstrap.Environment.Keys) -like 'FORGE_STORE_S3_*') { throw 'Remote bootstrap' }
            $task = & ./forge-process.ps1 -Task CairnXtask -TargetDir native
            if ($bootstrap.Environment.FORGE_STORE -ne 'tools') { throw 'Bootstrap lost its store' }
            if ($task.Environment.FORGE_STORE -ne 'native') { throw 'Host build could evict bootstrap units' }
            if ($task.Environment.FORGE_STORE_S3_READ_ONLY -ne 'true') { throw 'Read policy lost' }
            if ([int]$task.Environment.FORGE_JOBS -le 4) { throw 'No room for blocking transfers' }
            $env:CARGO_BUILD_JOBS = '2'
            $limited = & ./forge-process.ps1 -Task CairnXtask -TargetDir native
            if ($limited.Environment.FORGE_JOBS) { throw 'Replaced caller job limit' }
            Remove-Item Env:CARGO_BUILD_JOBS, Env:FORGE_STORE_S3_BUCKET, Env:CAIRN_RESTORED_UI_STORE
            $local = & ./forge-process.ps1 -Task CairnXtask -TargetDir native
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
fn host_reuse_and_desktop_matrix_follow_the_change_set() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = fs::read_to_string(root.join("../Cargo.toml"))
        .unwrap()
        .parse::<toml::Table>()
        .unwrap();
    let lock = fs::read_to_string(root.join("nsh.lock"))
        .unwrap()
        .parse::<toml::Table>()
        .unwrap();
    let locked = lock["package"].as_array().unwrap();
    let mut manifests = Vec::new();
    for (name, dep) in workspace["workspace"]["dependencies"].as_table().unwrap() {
        if let Some(path) = dep.get("path").and_then(toml::Value::as_str) {
            assert!(
                locked
                    .iter()
                    .any(|pkg| pkg.get("source").is_none() && pkg["name"].as_str() == Some(name)),
                "NSH follows {path} from the workspace root even though the host does not depend on it"
            );
            manifests.push(format!("{path}/Cargo.toml"));
        }
    }
    let output = Command::new("pwsh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HOST_MANIFESTS", manifests.join(";"))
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
            if ($missing.cache -ne 'warm' -or @(Get-Jobs $missing).Count -ne 1) { throw 'Missing snapshot must not multiply host builds or change the target' }
            $warm = Get-Plan @('desktop/src/results-table.tsx') @($env:GITHUB_REF)
            if ($warm.cache -cne 'warm') { throw 'Source changes must keep the warm target' }
            $jobs = Get-Jobs $warm
            $stages = 'ui,ui'
            if (($jobs.stage -join ',') -cne $stages) { throw 'Warm UI matrix mismatch' }
            if (($jobs.shard -join ',') -cne '1/2,2/2') { throw 'Warm UI shards mismatch' }
            if (@($jobs | Where-Object lineage -ne 'dev-ui').Count) { throw 'Warm UI lineage mismatch' }
            if (@($jobs | Where-Object publish -ne 'false').Count) { throw 'PR shards must not publish caches' }
            $native = Get-Plan @('README.md', 'xtask/nsh.lock')
            if ($native.cache -cne 'native') { throw 'The host lock changed' }
            $nativeJobs = Get-Jobs $native
            if ($nativeJobs.Count -ne 1 -or $nativeJobs[0].stage -cne 'ui' -or $nativeJobs[0].shard) { throw 'Rebuild the host only once' }
            if ($nativeJobs[0].publish -eq 'false') { throw 'Missing hosts must be eligible for trusted publication' }
            $env:GITHUB_BASE_REF = 'main'
            foreach ($scope in 'refs/pull/1/merge', 'refs/heads/main') {
                $cached = Get-Plan @('xtask/nsh.lock') @($scope)
                if ($cached.cache -ne 'warm' -or ((Get-Jobs $cached).stage -join ',') -cne $stages) { throw 'Cached UI must use the warm shards and target' }
            }
            $foreign = Get-Plan @('xtask/nsh.lock') @('refs/pull/2/merge')
            if ((Get-Jobs $foreign).stage -cne 'ui') { throw 'Foreign host cache changed the UI plan' }
            $uiOnly = Get-Plan @('desktop/tests/a.test.tsx') @($env:GITHUB_REF)
            if ($uiOnly.rust -cne 'false') { throw 'UI-only change must skip Rust suites' }
            $uiJobs = Get-Jobs $uiOnly
            if (($uiJobs.stage -join ',') -cne "$stages,bindings") { throw 'UI-only matrix mismatch' }
            if (($uiJobs | Where-Object stage -eq 'bindings').lineage -cne 'dev-bytecode') { throw 'Bindings lineage mismatch' }
            if ((& ./changes.ps1 -Warmup 'nsh-ui') -cnotcontains 'lineage=dev-ui') { throw 'UI warmup lineage mismatch' }
            $bytecode = & ./changes.ps1 -Warmup 'nsh-bytecode'
            if ($bytecode -cnotcontains 'lineage=dev-bytecode' -or $bytecode -cnotcontains 'install_nsh=true') { throw 'Bytecode warmup requires NSH and the bindings snapshot' }
            if ($bytecode -ccontains 'bundles=true') { throw 'The producer must restore its own host only once' }
            foreach ($consumer in 'release-desktop', 'quality-workspace') {
                $plan = & ./changes.ps1 -Warmup $consumer
                if ($plan -cnotcontains 'bundles=true' -or $plan -cnotcontains 'install_nsh=true') { throw "$consumer cannot prepare its bytecode input" }
            }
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
            $inputs = @(
                $env:HOST_MANIFESTS -split ';'
                'Cargo.toml', 'crates/cairn-core/src/lib.rs', 'desktop/ext/cairn-native/src/lib.rs', 'crates/cairn-shared/file_entry.rs'
                'desktop/ext/nsh-icon/src/lib.rs', 'desktop/locales/en-US.ftl', 'assets/illustrations/catalog-dark.svg', 'assets/fonts/NotoSerifSC-Regular.ttf'
                'xtask/nsh.lock', 'desktop/nsh.lock', 'desktop/nsh.json', 'rust-toolchain.toml', 'forge-toolchain.toml'
                '.cargo/config.toml', 'desktop/.cargo/config.toml', 'xtask/src/nsh_hosts.rs', 'xtask/forge-process.ps1'
            )
            foreach ($path in $inputs) {
                if ((Get-Plan @('README.md', $path)).cache -cne 'native') { throw "$path must invalidate the native host" }
            }
            foreach ($path in 'Cargo.lock', 'crates/tests/cairn-core/filter/tests.rs', 'crates/tests/cairn-core/integration/query_seam.rs', 'crates/cairn-service/tests/platform_seam.rs', 'crates/cairn-host/Cargo.toml', 'crates/cairn-app/build.rs', 'crates/cairn-shared/build_winres.rs') {
                $plan = Get-Plan @('desktop/tests/a.test.tsx', $path)
                if ($plan.cache -cne 'warm' -or $plan.rust -cne 'true') { throw "$path needs Rust verification without rebuilding the host" }
            }
            $env:CAIRN_COLD_RUN = 'true'
            $manual = Get-Plan @('desktop/src/results-table.tsx')
            if ($manual.cache -cne 'cold') { throw 'Manual cold run must use the cold target' }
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
            if ($push.cache -cne 'warm' -or $push.rust -cne 'true') { throw 'Main push must keep shared caches and the full suite' }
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
fn ci_timing_reports_slow_success_and_propagates_failure_across_job_pages() {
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
    let wrapper = r#"
$ErrorActionPreference = 'Stop'
function gh {
    param([Parameter(ValueFromRemainingArguments=$true)][string[]]$GhArgs)
    $global:LASTEXITCODE = 0
    switch ($GhArgs[1]) {
        'repos/{owner}/{repo}/actions/runs/201' {
            $run = @{
                id=201; run_number=201; run_attempt=2; path='.github/workflows/ci.yml'
                status='completed'; conclusion=$env:RESULT; event='push'; head_branch='main'; head_sha='201abc'
                created_at='2025-12-31T00:00:00Z'; updated_at='2026-01-01T00:03:10Z'; run_started_at='2026-01-01T00:00:00Z'
            }
            ConvertTo-Json -InputObject @($run) -Compress
        }
        'repos/{owner}/{repo}/actions/runs/201/attempts/2/jobs?per_page=100' {
            $pages = Get-Content -Raw (Join-Path $env:FIXTURE_DIR 'jobs.json') | ConvertFrom-Json
            $pages[1].jobs[1].steps = @(@{name="Check elapsed time ($env:TARGET s) [$env:CLASS]"})
            ConvertTo-Json -InputObject $pages -Depth 8 -Compress
        }
        default { throw "unexpected gh invocation: $($GhArgs -join ' ')" }
    }
}
& ./ci-timing.ps1 -RunId 201
exit $LASTEXITCODE
"#;
    for (limit, class, result) in [
        (180, "warm", "success"),
        (180, "native", "success"),
        (420, "cold", "success"),
        (180, "warm", "failure"),
    ] {
        let output = Command::new("pwsh")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("FIXTURE_DIR", dir.path())
            .env("TARGET", limit.to_string())
            .env("CLASS", class)
            .env("RESULT", result)
            .args(["-NoProfile", "-Command", wrapper])
            .output()
            .expect("launch ci-timing fixture");
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            output.status.success(),
            result == "success",
            "{text} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            text.contains(&format!("CI #201 attempt 2 201abc {class}")),
            "{text}"
        );
        assert!(text.contains(&format!("Wall 190/{limit} s")), "{text}");
        assert_eq!(text.contains("exceeded"), limit < 190, "{text}");
        assert!(text.contains("4 jobs"), "{text}");
    }
}

#[test]
fn native_host_identity_tracks_dependencies_but_not_product_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new("pwsh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("TEST_MANIFEST", dir.path().join("app.json"))
        .args([
            "-NoProfile",
            "-Command",
            r#"
            $ErrorActionPreference = 'Stop'
            $app = Get-Content -Raw ../desktop/nsh.json | ConvertFrom-Json -AsHashtable
            function Get-TestKey {
                ConvertTo-Json $app -Depth 100 | Set-Content -LiteralPath $env:TEST_MANIFEST
                & ./native-input.ps1 -AppManifest $env:TEST_MANIFEST
            }
            $initial = & ./native-input.ps1
            $app.version = '8.7.6'
            $app.build += 1
            if ((Get-TestKey) -cne $initial) { throw 'Product metadata invalidated the host' }
            $app.dependencies.Remove('cairn-native')
            if ((Get-TestKey) -ceq $initial) { throw 'Changed native dependency reused the host' }
        "#,
        ])
        .output()
        .expect("launch native input probe");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_mixed_change_always_verifies_code() {
    let output = Command::new("pwsh")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["-NoProfile", "-Command", r#"
            $ErrorActionPreference = 'Stop'
            $env:GITHUB_REF = 'refs/heads/main'
            function Get-Plan([string[]]$files) {
                $plan = @{}
                foreach ($entry in & ./changes.ps1 -Paths $files) {
                    $key, $value = $entry -split '=', 2
                    $plan[$key] = $value
                }
                $plan
            }
            function Assert-Plan([string[]]$files, [string]$expected) {
                $plan = Get-Plan $files
                $quality = @($plan.quality | ConvertFrom-Json)
                if ($quality.Count -ne 1 -or !$quality[0].lineage) { throw 'Expected a single quality workload' }
                $tests = @($plan.tests | ConvertFrom-Json)
                $desktop = @($plan.desktop_jobs | ConvertFrom-Json)
                $stages = ($quality + $tests + $desktop).stage -join ','
                if (($tests.Count -gt 0) -ne ($plan.rust -eq 'true')) { throw "Rust plan mismatch" }
                if ($tests.stage -match '^(ui|windows|headless)$') { throw "UI blocks Rust inventory comparison" }
                if ($desktop.Count) {
                    $ui = @($desktop | Where-Object stage -eq 'ui')
                    if ($ui.Count -ne 1) { throw "Expected one complete desktop suite" }
                    $warm = & ./changes.ps1 -Warmup 'nsh-ui'
                    if ($warm -cnotcontains "lineage=$($ui.lineage)") { throw "Warmup and CI disagree" }
                }
                if ($stages -cne $expected) { throw "$files produced $stages" }
            }
            $bytecode = & ./changes.ps1 -Warmup 'nsh-bytecode'
            if ($bytecode -cnotcontains 'lineage=dev-bytecode') { throw 'Missing desktop verification snapshot' }
            $full = 'rust-quality,engine,desktop,ui'
            Assert-Plan @() $full
            function Assert-Reference {
                $plan = Get-Plan @()
                $rust = $plan.tests | ConvertFrom-Json
                if (($rust.Where({ $_.inventory }).stage -join ',') -cne 'engine,desktop') { throw 'Missing inventory comparison' }
                if (($rust.Where({ $_.wrapper }).stage -join ',') -cne 'desktop') { throw 'Expected one Forge wrapper check' }
            }
            $env:GITHUB_EVENT_NAME = 'pull_request'
            $env:CAIRN_COLD_RUN = 'false'
            Assert-Reference
            $env:GITHUB_EVENT_NAME = 'workflow_dispatch'
            $env:CAIRN_COLD_RUN = 'true'
            Assert-Reference
            $env:GITHUB_EVENT_NAME = 'push'
            $env:CAIRN_COLD_RUN = 'false'
            $plan = Get-Plan @()
            if (($plan.tests | ConvertFrom-Json).Where({ $_.inventory -or $_.wrapper }).Count) { throw 'Unexpected reference workload' }
            Assert-Plan @('crates/cairn-worker/src/lib.rs') $full
            $env:GITHUB_EVENT_NAME = 'workflow_dispatch'
            Assert-Plan @('docs/a.md', 'README.md') 'docs'
            Assert-Plan @('.github/workflows/forge-warmup.yml') 'automation'
            Assert-Plan @('desktop/tests/a.test.tsx') 'repository,ui,bindings'
            Assert-Plan @('crates/cairn-worker/src/lib.rs') 'rust-quality,engine,desktop'
            foreach ($path in 'Cargo.lock', 'forge-toolchain.toml', '.github/workflows/ci.yml', 'desktop/App.tsx', 'xtask/src/main.rs', 'unclassified') {
                Assert-Plan @('README.md', $path) $full
            }
        "#])
        .output().expect("launch plan checks");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
