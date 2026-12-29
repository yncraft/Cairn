# SPDX-License-Identifier: Apache-2.0
param(
    [string]$AppManifest = (Join-Path $PSScriptRoot '../desktop/nsh.json'),
    [ValidateSet('dev-ui', 'dev-bytecode')][string]$Lineage,
    [switch]$Check
)
$root = Split-Path -Parent $PSScriptRoot
$ErrorActionPreference = 'Stop'

$paths = switch ($Lineage) {
    'dev-ui' {
        $role = 'ui'
        'desktop/.nsh/rust/.built'
        'desktop/target/debug/nsh-app-*-describe.exe'
        'desktop/target/debug/nsh-app-*-test.exe'
        'desktop/target/debug/nsh-app-*-windows-host.exe'
    }
    'dev-bytecode' {
        $role = 'describe'
        'desktop/.nsh/rust-describe/.built'
        'desktop/target/describe/nsh-app-*-describe.exe'
    }
}

if ($Check) {
    if (!$Lineage) { throw 'Specify a native workload' }
    foreach ($pattern in $paths) {
        $path = Join-Path $root $pattern
        if ($pattern.EndsWith('.built')) { $path = Join-Path $path '*.json' }
        if (!(Get-ChildItem -Path $path -File | Where-Object Length -gt 0)) { throw "Missing NSH output: $path" }
    }
    return
}

$hash = [Security.Cryptography.IncrementalHash]::CreateHash('SHA256')
function Add-NativeInput([string]$path) {
    if ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint) { throw "Unexpected native input link: $path" }
    if ([IO.Directory]::Exists($path)) {
        $entries = [IO.Directory]::GetFileSystemEntries($path)
        [array]::Sort($entries, [StringComparer]::OrdinalIgnoreCase)
        foreach ($entry in $entries) { Add-NativeInput $entry }
    } else {
        $relative = [IO.Path]::GetRelativePath($root, $path).Replace('\', '/')
        $bytes = [IO.File]::ReadAllBytes($path)
        $hash.AppendData([Text.Encoding]::UTF8.GetBytes("$relative`0"))
        $hash.AppendData([BitConverter]::GetBytes($bytes.Length))
        $hash.AppendData($bytes)
    }
}
try {
    . (Join-Path $PSScriptRoot 'native-sources.ps1')
    foreach ($item in $nativeFiles + $nativeTrees) {
        Add-NativeInput (Join-Path $root $item)
    }
    foreach ($pattern in $nativeResources) {
        foreach ($file in Get-ChildItem -Path (Join-Path $root $pattern) -File | Sort-Object Name) {
            Add-NativeInput $file.FullName
        }
    }
    $manifest = Get-Content -Raw -LiteralPath $AppManifest | ConvertFrom-Json -AsHashtable
    $manifest.Remove('version')
    $manifest.Remove('build')
    $native = ConvertTo-Json $manifest -Depth 100 -Compress
    $hash.AppendData([Text.Encoding]::UTF8.GetBytes($native))
    $digest = [Convert]::ToHexString($hash.GetHashAndReset()).ToLowerInvariant()
} finally {
    $hash.Dispose()
}

if (!$Lineage) { return $digest }
@{ key = "nsh-host-$role-$digest"; digest = $digest; paths = $paths -join "`n" } | ConvertTo-Json -Compress
