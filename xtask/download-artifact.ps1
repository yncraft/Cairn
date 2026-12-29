# SPDX-License-Identifier: Apache-2.0
param([long]$Id, [string]$Destination)
$ErrorActionPreference = 'Stop'
$archive = [IO.Path]::GetTempFileName()
try {
    $uri = "$env:GITHUB_API_URL/repos/$env:GITHUB_REPOSITORY/actions/artifacts/$Id/zip"
    $headers = @{ Authorization = "Bearer $env:CAIRN_ARTIFACT_TOKEN" }
    try {
        Invoke-WebRequest -Uri $uri -Headers $headers -OutFile $archive
    } catch [Microsoft.PowerShell.Commands.HttpResponseException] {
        if ($_.Exception.Response.StatusCode -ne 404) { throw }
        return 'pending'
    }
    [IO.Compression.ZipFile]::ExtractToDirectory($archive, $Destination)
    'ready'
} finally {
    Remove-Item -LiteralPath $archive
}
