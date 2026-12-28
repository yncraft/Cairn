# SPDX-License-Identifier: Apache-2.0
param([string]$Workspace = (Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference = 'Stop'

$manifest = Get-Content -LiteralPath (Join-Path $Workspace 'Cargo.toml') -Raw
if ($manifest -notmatch '(?m)^\s*nsh-core\s*=\s*"=(\d+\.\d+\.\d+)"\s*$') {
    throw "Expected an exact nsh-core version in $Workspace/Cargo.toml"
}
$Matches[1]
