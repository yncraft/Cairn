# SPDX-License-Identifier: Apache-2.0
param(
    [string]$ToolsDir,
    [switch]$ResolveOnly
)
$ErrorActionPreference = 'Stop'
$pin = @{}
foreach ($line in Get-Content -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'forge-toolchain.toml')) {
    if ($line -notmatch '^(version|asset|sha256) = "([a-zA-Z0-9._-]+)"$') { throw "Invalid Forge pin: $line" }
    $pin.Add($Matches[1], $Matches[2])
}
$version = "v$($pin.version)"
$archive = $pin.asset
$sha256 = $pin.sha256
$destination = if ($ToolsDir) {
    Join-Path $ToolsDir "forge-$version"
} else {
    $configured = $env:FORGE_HOME
    if (!$configured) { $configured = [Environment]::GetEnvironmentVariable('FORGE_HOME', 'User') }
    if ($configured) { $configured } else { Join-Path $HOME ".local/share/cairn/tools/forge-$version" }
}
$destination = [IO.Path]::GetFullPath($destination, $PWD.Path)
$manifest = Join-Path $destination 'manifest.json'
if (Test-Path -LiteralPath $manifest) {
    $installed = (Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json).version
    if ($installed -cne $version) { throw "Expected Forge $version, found $installed in $destination. Update FORGE_HOME." }
    if (Test-Path -LiteralPath (Join-Path $destination 'bin/forge.exe') -PathType Leaf) {
        return $destination
    }
}
if ($ResolveOnly) { throw "Forge $version missing at $destination. Run ./scripts/install-forge.ps1." }
New-Item -ItemType Directory -Path $destination -Force | Out-Null
$file = Join-Path $destination $archive
Invoke-WebRequest "https://github.com/0xtlt/forge/releases/download/$version/$archive" -OutFile $file
try {
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $sha256) {
        throw "Checksum mismatch for $archive"
    }
    $tar = if ($env:SystemRoot) { Join-Path $env:SystemRoot 'System32\tar.exe' } else { '' }
    if (-not $tar -or -not (Test-Path -LiteralPath $tar)) { $tar = 'tar' }
    & $tar -xzf $file -C $destination
    if ($LASTEXITCODE) { throw "Cannot extract $archive" }
} finally {
    Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue
}
$destination
