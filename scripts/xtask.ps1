# SPDX-License-Identifier: Apache-2.0
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ($args[0] -eq 'ci-timing') {
    if ($args.Count -notin 2, 3) { throw 'Usage: xtask.ps1 ci-timing RUN_ID [warm|cold]' }
    $parameters = @{ RunId = $args[1] }
    if ($args.Count -eq 3) { $parameters.Cache = $args[2] }
    & (Join-Path $root 'xtask/ci-timing.ps1') @parameters
    exit $LASTEXITCODE
}
if ($args[0] -eq 'classify-changes') {
    $plan = & (Join-Path $root 'xtask/changes.ps1')
    $plan
    if ($args[1]) {
        $cache = [string]($plan -clike 'cache=*') -creplace '^cache=', ''
        & (Join-Path $root 'xtask/ci-timing.ps1') -Plan $args[1] -Cache $cache
    }
    exit 0
}
if (!$env:FORGE_HOME) {
    $pin = Get-Content -Raw (Join-Path $root 'forge-toolchain.toml')
    if ($pin -notmatch '(?m)^version = "([^"]+)"') { throw 'Missing pinned Forge version' }
    $env:FORGE_HOME = Join-Path $root "target/tools/forge-v$($Matches[1])"
}
$env:PATH = "$(Join-Path $env:FORGE_HOME bin);$env:PATH"
$env:FORGE_EXPERIMENTAL_WINDOWS = '1'
$env:FORGE_NO_LLVM_FALLBACK = '1'
$env:FORGE_LTO = '0'
$env:FORGE_TURBO = '1'
$env:FORGE_LINKER = 'lld'
Remove-Item Env:\FORGE_LAZY_LIBS -ErrorAction SilentlyContinue
if (!$env:FORGE_STORE) { $env:FORGE_STORE = Join-Path $root 'target/forge/store' }
$forge = Join-Path $env:FORGE_HOME 'bin/forge.exe'
$warming = $args[0] -eq 'cache' -and $args[1] -eq 'warm'
$cacheCommand = $args[0] -eq 'cache' -and !$warming
function Invoke-CairnTool([Diagnostics.ProcessStartInfo]$start, [string[]]$arguments) {
    $start.WorkingDirectory = $root
    $start.Environment['RUSTUP_TOOLCHAIN'] = $toolchain
    foreach ($argument in $arguments) { $start.ArgumentList.Add($argument) }
    $measure = ($env:GITHUB_ACTIONS -or $env:CAIRN_TIMINGS) -and
        !$env:FORGE_TIMINGS_LOG -and !$cacheCommand -and $arguments[0] -ne 'store'
    if ($measure) {
        $log = [IO.Path]::GetTempFileName()
        $start.Environment['FORGE_TIMINGS_LOG'] = $log
        $start.Environment['FORGE_EXPLAIN_MISSES'] = '1'
        if ($start.FileName -eq $forge) { $start.Environment['FORGE_TRACE'] = 'front' }
    }
    try {
        $process = [Diagnostics.Process]::Start($start)
        $process.WaitForExit()
        if ($measure -and (Get-Item $log).Length) {
            & $forge timings --from-log $log --top 8
            if ($start.FileName -ne $forge) {
                $misses = foreach ($line in [IO.File]::ReadLines($log)) {
                    $unit = $line.Split("`t")
                    if ($unit[0] -eq 'unit' -and $unit[6] -eq 'miss') {
                        [pscustomobject]@{ Crate = $unit[1]; Reason = $unit[8]; Duration = [long]$unit[5] - [long]$unit[4] }
                    }
                }
                $misses | Group-Object Reason | ForEach-Object {
                    $slowest = $_.Group | Sort-Object Duration -Descending | Select-Object -First 5 -ExpandProperty Crate
                    Write-Host "Forge misses ($($_.Count)) $($_.Name) — $($slowest -join ', ')"
                }
            }
        }
        if ($process.ExitCode) { exit $process.ExitCode }
    } finally {
        if ($measure) { Remove-Item -LiteralPath $log }
    }
}

Push-Location $root
try {
    $toolchain = $env:CAIRN_RUST_CHANNEL ?? (& (Join-Path $root 'xtask/rust-toolchain.ps1'))
    if ($env:GITHUB_ACTIONS -or $env:CAIRN_TIMINGS) {
        $archiver = if ($env:AR_x86_64_pc_windows_msvc) { Split-Path $env:AR_x86_64_pc_windows_msvc -Leaf } else { "MSVC lib $env:ARFLAGS_x86_64_pc_windows_msvc" }
        Write-Host "Rust toolchain: $toolchain, native archiver: $archiver"
    }
    $needsGates = switch ($args[0]) {
        'check' { $true }
        'verify' { $true }
        'ci-release' { $true }
        'package' { $true }
        'ci-verify' { $args[1] -in 'docs', 'repository', 'quality', 'rust-quality', 'automation' }
        'cache' { $warming -and $args[2] -eq 'quality-workspace' }
        default { $args[0] -like 'check-*' }
    }
    $features = @(
        if (!$needsGates) { '--no-default-features' }
        switch ($args[0]) {
            'ci-verify' { if ($args[1] -eq 'ui') { '--features'; 'desktop-tests' } }
            'test-desktop' { '--features'; 'desktop-tests' }
            'bench-query' { '--features'; 'bench' }
            'ci-release' { '--features'; 'package' }
            'sign-update' { '--features'; 'package' }
            'package' { '--features'; 'package' }
            'cache' {
                if ($args -contains '--remote') { '--features'; 'cache' }
                if ($warming -and $args[2] -eq 'nsh-ui') { '--features'; 'desktop-tests' }
            }
        }
    )
    $profile = if ($args[0] -eq 'bench-query') { 'release' } else { 'dev' }
    $desktopTests = $features -contains 'desktop-tests'
    $taskTarget = if ($desktopTests) {
        Join-Path $root 'desktop/target'
    } elseif ($env:CARGO_TARGET_DIR) {
        [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR, $root)
    } else {
        Join-Path $root 'target/forge/target'
    }
    $xtaskTarget = if ($profile -eq 'dev' -and !$desktopTests) {
        Join-Path (Split-Path -Parent $taskTarget) 'xtask-target'
    } else {
        $taskTarget
    }
    $build = @('build', '--profile', $profile, '--no-llvm-fallback', '--locked', '-p', 'xtask', '--bin', 'CairnXtask') + $features
    if ($env:CAIRN_COLD_RUN -eq 'true') { $build += '--no-store' }
    $launcher = Join-Path $root 'xtask/forge-process.ps1'
    $bootstrap = & $launcher -Bootstrap $forge -TargetDir $xtaskTarget
    if ($profile -eq 'dev') { $bootstrap.Environment['FORGE_CODEGEN_THREADS'] = '1' }
    Invoke-CairnTool $bootstrap $build

    $dir = if ($profile -eq 'dev') { 'debug' } else { 'release' }
    $task = & $launcher -Task (Join-Path $xtaskTarget "$dir/CairnXtask.exe") -TargetDir $taskTarget
    Invoke-CairnTool $task $args
    exit 0
} finally {
    Pop-Location
}
