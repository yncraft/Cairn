# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory)][string]$Directory,
    [string]$Source = '.',
    [string]$ShippedDesktop = 'desktop',
    [long]$Build,
    [string]$Notes
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$app = Get-Content -Raw -LiteralPath (Join-Path $ShippedDesktop 'nsh.json') | ConvertFrom-Json
if (!$PSBoundParameters.ContainsKey('Build')) { $Build = $app.build }
$version = $app.version
$output = (Resolve-Path -LiteralPath $Directory).Path
$packageName = "$($app.id)-$Build.nshpkg"
$archiveName = "Cairn-$version-windows-x86_64.zip"
$package = Join-Path $output $packageName
$archive = Join-Path $output $archiveName
Copy-Item -LiteralPath (Join-Path $output 'CairnSetup.exe') -Destination $archive
$keys = Join-Path $env:RUNNER_TEMP 'nsh-keys'
New-Item -ItemType Directory -Path $keys | Out-Null
$releaseKey = Join-Path $keys 'release.secret'
$cert = Join-Path $keys 'release.cert'
$updateKey = Join-Path $keys 'update.secret'
$root = Join-Path $keys 'root.pub'
$notesFile = Join-Path $keys 'notes.md'
try {
    [IO.File]::WriteAllText($releaseKey, $env:NSH_RELEASE_KEY.Trim())
    [IO.File]::WriteAllText($cert, $env:NSH_RELEASE_CERT.Trim())
    [IO.File]::WriteAllText($updateKey, $env:NSH_UPDATE_KEY.Trim())
    [IO.File]::WriteAllText($root, $app.updater.packages.roots[0])
    [IO.File]::WriteAllText($notesFile, $Notes)
    & "$PSScriptRoot/xtask.ps1" publish-bundle --source $Source '--' --key $releaseKey --cert $cert --app-version $version --build $Build -o $package
    if ($LASTEXITCODE) { throw "NSH package build failed ($LASTEXITCODE)" }
    nsh verify $package --root $root
    $url = "https://github.com/$env:GITHUB_REPOSITORY/releases/download/v$version"
    nsh update-manifest --entry $ShippedDesktop $archive --package $package --notes $notesFile --key $updateKey -o $output --base-url $url
} finally {
    Remove-Item -LiteralPath $releaseKey,$cert,$updateKey -ErrorAction SilentlyContinue
}
$manifest = Get-Content -Raw -LiteralPath (Join-Path $output 'latest.json') | ConvertFrom-Json
if ($manifest.package.build -ne $Build -or !$manifest.platforms.'windows-x86_64') {
    throw 'Generated latest.json lacks the requested package build or the Windows asset'
}
"package_name=$packageName" >> $env:GITHUB_OUTPUT
"archive_name=$archiveName" >> $env:GITHUB_OUTPUT
