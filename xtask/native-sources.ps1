# SPDX-License-Identifier: Apache-2.0

$nativeFiles = @(
    'rust-toolchain.toml', 'forge-toolchain.toml', '.cargo/config.toml', 'desktop/.cargo/config.toml'
    'Cargo.toml', 'xtask/nsh.lock', 'xtask/src/nsh_hosts.rs', 'xtask/forge-process.ps1', 'desktop/nsh.lock'
    'crates/cairn-shared/forge_env.rs', 'crates/cairn-shared/identity.rs', 'crates/cairn-shared/format_count.rs'
    'crates/cairn-shared/file_entry.rs', 'crates/cairn-shared/file_id.rs', 'crates/cairn-shared/win32_descriptor.rs'
    'crates/cairn-shared/win32_path.rs', 'crates/cairn-shared/win32_wide.rs'
)
$nativeTrees = @(
    'desktop/ext'
    $lock = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'nsh.lock')
    foreach ($package in $lock -csplit '(?m)^\[\[package\]\]') {
        if ($package -cmatch '(?m)^source = ' -or $package -cnotmatch '(?m)^name = "([A-Za-z0-9_-]+)"') { continue }
        $path = "crates/$($Matches[1])"
        if (Test-Path -LiteralPath "$PSScriptRoot/../$path/Cargo.toml") { $path }
    }
)
$nativeResources = 'desktop/locales/*.ftl','assets/fonts/*.ttf','assets/fonts/*.otf','assets/icons/*.svg','assets/illustrations/*.svg'

function Test-NativeInput([string]$Path) {
    if ($Path -cin $nativeFiles -or $Path -ceq 'desktop/nsh.json') { return $true }
    foreach ($tree in $nativeTrees) {
        if ($Path.StartsWith("$tree/", [StringComparison]::Ordinal)) { return $true }
    }
    foreach ($pattern in $nativeResources) {
        if ($Path -clike $pattern) { return $true }
    }
    return $false
}
