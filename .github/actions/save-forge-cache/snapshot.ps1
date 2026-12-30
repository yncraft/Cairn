# SPDX-License-Identifier: Apache-2.0
[CmdletBinding()]
param(
    [Parameter(Mandatory, ParameterSetName='Restore')][string]$Lineage,
    [Parameter(Mandatory, ParameterSetName='Restore')][string]$Paths,
    [Parameter(Mandatory, ParameterSetName='Restore')][string]$Primary,
    [Parameter(ParameterSetName='Restore')][string]$Matched,
    [Parameter(Mandatory, ParameterSetName='Publish')][string]$Snapshot
)
$ErrorActionPreference = 'Stop'
function Get-SnapshotEntries($plan) {
    $paths = $plan.paths.Trim() -split '\r?\n'
    $files = [IO.Directory]::GetFiles((Join-Path $paths[0] 'v2/units'), '*', 'AllDirectories')
    if ($paths.Count -gt 1) {
        $files += [IO.Directory]::GetFiles($paths[1], '*.crate', 'AllDirectories')
    }
    [Array]::Sort($files, [StringComparer]::Ordinal)
    $files -join "`n"
}

if ($PSCmdlet.ParameterSetName -eq 'Restore') {
    $policy = @{
        'dev-ui-tools' = @{ limit = '500M' }
        'dev-ui' = @{ limit = '3900M'; complete = $true }
        'dev-bytecode' = @{ limit = '2500M' }
        'dev-desktop' = @{ limit = '1800M' }
        'dev-engine' = @{ limit = '1500M' }
        'quality-workspace' = @{ limit = '2000M' }
        'release-desktop' = @{ limit = '2200M'; complete = $true }
        'release-engine' = @{ limit = '1100M'; complete = $true }
    }[$Lineage]
    if (!$policy) { throw "Unknown Forge cache lineage $Lineage" }
    $prefix = $Primary -replace '-main$', '-'
    $plan = @{ prefix = $prefix; limit = $policy.limit; paths = $Paths }
    if ($Matched -and $Matched.StartsWith($prefix)) {
        $plan.inventory = [IO.Path]::GetTempFileName()
        [IO.File]::WriteAllText($plan.inventory, (Get-SnapshotEntries $plan))
    }
    if ($policy.complete) {
        $plan.started = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    }
    $plan | ConvertTo-Json -Compress
    return
}

$plan = $Snapshot | ConvertFrom-Json
if ($plan.inventory) {
    $restored = [IO.File]::ReadAllText($plan.inventory)
    Remove-Item -LiteralPath $plan.inventory
    if (!$plan.started -and $restored -ceq (Get-SnapshotEntries $plan)) { return }
}

$options = @('--max-size', $plan.limit, '--lock-timeout', '15')
if ($plan.started) {
    # Forge touches manifests on reuse. Only complete builds visit every required unit.
    $elapsed = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - $plan.started
    $hours = [TimeSpan]::FromMilliseconds($elapsed + 1000).TotalHours.ToString('R', [cultureinfo]::InvariantCulture)
    $options += '--older-than', "${hours}h"
}
$env:FORGE_STORE = ($plan.paths -split '\r?\n')[0]
& (Join-Path $env:FORGE_HOME 'bin/forge.exe') store gc @options | Out-Host
if ($LASTEXITCODE) { throw "forge store gc exited with $LASTEXITCODE" }
if ($plan.inventory -and $restored -ceq (Get-SnapshotEntries $plan)) { return }
$plan.prefix
