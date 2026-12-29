# SPDX-License-Identifier: Apache-2.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$TargetDir,
    [Parameter(Mandatory, ParameterSetName='Bootstrap')][string]$Bootstrap,
    [Parameter(Mandatory, ParameterSetName='Task')][string]$Task
)

$start = [Diagnostics.ProcessStartInfo]::new(($Bootstrap ? $Bootstrap : $Task))
$start.Environment['CARGO_TARGET_DIR'] = $TargetDir

function Test-NativeSetting([string]$name) {
    foreach ($key in $name, "HOST_$name", "${name}_x86_64_pc_windows_msvc", "${name}_x86_64-pc-windows-msvc") {
        if (Test-Path -LiteralPath "Env:$key") { return $true }
    }
    return $false
}
if ($IsWindows -and !(Test-NativeSetting CFLAGS) -and !(Test-NativeSetting CXXFLAGS) -and
    !(Test-NativeSetting ARFLAGS) -and !(Test-Path Env:CC_SHELL_ESCAPED_FLAGS)) {
    $root = Split-Path -Parent $PSScriptRoot
    $flags = "/experimental:deterministic `"/pathmap:$TargetDir=target`" `"/pathmap:$root=cairn`""
    foreach ($compiler in 'CC', 'CXX') {
        if (Test-NativeSetting $compiler) { continue }
        $start.Environment['CC_SHELL_ESCAPED_FLAGS'] = '1'
        $name = if ($compiler -eq 'CC') { 'CFLAGS' } else { 'CXXFLAGS' }
        $start.Environment["${name}_x86_64_pc_windows_msvc"] = $flags
    }
}

if ($env:CAIRN_COLD_RUN -eq 'true') {
    $start.Environment['CARGO_INCREMENTAL'] = '0'
}
[void]$start.Environment.Remove('FORGE_CODEGEN_THREADS')
if ($PSCmdlet.ParameterSetName -eq 'Bootstrap') {
    [void]$start.Environment.Remove('CAIRN_ARTIFACT_TOKEN')
    foreach ($name in @($start.Environment.Keys) -like 'FORGE_STORE_S3_*') {
        [void]$start.Environment.Remove($name)
    }
    return $start
}

if ($env:CAIRN_RESTORED_UI_STORE) { $start.Environment['FORGE_STORE'] = $env:CAIRN_RESTORED_UI_STORE }
$start.Environment['FORGE_STORE_S3_PREFIX'] = 'forge'
$start.Environment['FORGE_STORE_S3_REGION'] = 'auto'
$cores = [Environment]::ProcessorCount
# Forge holds a worker through each synchronous S3 transfer.
if ($env:FORGE_STORE_S3_BUCKET -and $cores -lt 8 -and
    !$env:FORGE_JOBS -and !$env:CARGO_BUILD_JOBS -and !$env:FORGE_POWER) {
    $start.Environment['FORGE_JOBS'] = [string][Math]::Min(8, 2 * $cores)
}
$start
