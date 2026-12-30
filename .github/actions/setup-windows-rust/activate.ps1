# SPDX-License-Identifier: Apache-2.0
param([Parameter(Mandatory)][int]$Installer)
$ErrorActionPreference = 'Stop'

$worker = Get-Process -Id $Installer -ErrorAction Ignore
if ($worker) { $worker.WaitForExit() }
$tools = Get-Content -Raw -LiteralPath "$env:RUNNER_TEMP/tools-$Installer.json" | ConvertFrom-Json
if ($tools.Error) { throw $tools.Error }

$cargo = Join-Path $env:RUNNER_TEMP 'cargo'
$bin = Join-Path $cargo 'bin'
$store = Join-Path $env:RUNNER_TEMP 'forge-store'
$native = Join-Path $env:RUNNER_TEMP 'nsh-store'
# Forge store status includes transfers by previous runners.
foreach ($directory in $store, $native) {
    $stats = Join-Path $directory 'v2/stats.log'
    if (Test-Path -LiteralPath $stats) { Remove-Item -LiteralPath $stats }
}
New-Item -ItemType Directory -Force -Path $bin, "$cargo/registry/cache", "$cargo/registry/index", $store | Out-Null
@(
    "CAIRN_RUST_CHANNEL=$($tools.Channel)"
    "RUSTUP_HOME=$($tools.RustupHome)"
    "FORGE_HOME=$($tools.ForgeHome)"
    "FORGE_STORE=$store"
    if ($env:HOST_INPUT) { "CAIRN_NSH_HOST_INPUT=$env:HOST_INPUT" }
    if ($env:LINEAGE -eq 'dev-ui') {
        "CAIRN_NSH_STORE=$native"
        if ($env:HOST_RESTORED -eq 'true') { 'CAIRN_UI_HOST_RESTORED=true' }
    }
    "CARGO_HOME=$cargo"
    if ($tools.Archiver) { "AR_x86_64_pc_windows_msvc=$($tools.Archiver)" }
    if ($tools.Flags) { "ARFLAGS_x86_64_pc_windows_msvc=$($tools.Flags)" }
) | Add-Content -LiteralPath $env:GITHUB_ENV
@($bin) + $tools.Bin | Add-Content -LiteralPath $env:GITHUB_PATH
