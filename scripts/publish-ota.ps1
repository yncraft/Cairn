# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][string]$Directory,
    [string]$Source = '.',
    [string]$ShippedDesktop = 'desktop',
    [Parameter(Mandatory)][long]$Build
)
$ErrorActionPreference = 'Stop'
$app = Get-Content -Raw -LiteralPath (Join-Path $ShippedDesktop 'nsh.json') | ConvertFrom-Json
$packageName = "$($app.id)-$Build.nshpkg"
$package = Join-Path (Resolve-Path $Directory) $packageName
$key = New-TemporaryFile
$cert = New-TemporaryFile
try {
    [IO.File]::WriteAllText($key.FullName, $env:NSH_RELEASE_KEY.Trim())
    [IO.File]::WriteAllText($cert.FullName, $env:NSH_RELEASE_CERT.Trim())
    & "$PSScriptRoot/xtask.ps1" publish-bundle --source $Source '--' --key $key.FullName --cert $cert.FullName --app-version $app.version --build $Build -o $package
    if ($LASTEXITCODE) { throw "NSH package build failed ($LASTEXITCODE)" }
} finally {
    Remove-Item -LiteralPath $key.FullName,$cert.FullName
}
"package_name=$packageName" >> $env:GITHUB_OUTPUT
