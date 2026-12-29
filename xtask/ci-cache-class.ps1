# SPDX-License-Identifier: Apache-2.0

$nativeFiles = 'rust-toolchain.toml','forge-toolchain.toml','.cargo/config.toml','desktop/.cargo/config.toml',
    'Cargo.toml','Cargo.lock','xtask/nsh.lock','xtask/src/nsh_hosts.rs','xtask/forge-process.ps1','desktop/nsh.lock'
$nativeTrees = 'crates','desktop/ext'
$nativeResources = 'desktop/locales/*.ftl','assets/fonts/*.ttf','assets/fonts/*.otf','assets/icons/*.svg','assets/illustrations/*.svg'

function Test-CacheInputPath([string]$Path) {
    if ($Path -cin $nativeFiles -or $Path -ceq 'desktop/nsh.json' -or $Path -clike '*/Cargo.toml') { return $true }
    foreach ($tree in $nativeTrees) {
        if ($Path.StartsWith("$tree/", [StringComparison]::Ordinal)) { return $true }
    }
    foreach ($pattern in $nativeResources) {
        if ($Path -clike $pattern) { return $true }
    }
    return $false
}
