# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory, ParameterSetName='Report', Position=0)][long]$RunId,
    [Parameter(Position=1)][ValidateSet('warm','cold')][string]$Cache = 'warm',
    [Parameter(Mandatory, ParameterSetName='Plan')][string]$Plan
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ci-cache-class.ps1')

function Get-ApiData([string]$path) {
    $json = gh api "repos/{owner}/{repo}/actions/runs/$path" --paginate --slurp
    if ($LASTEXITCODE) { throw "Cannot read Actions run $RunId" }
    $json | ConvertFrom-Json
}

function Get-RunInfo([long]$runId) {
    $data = Get-ApiData $runId
    if ($data -is [array]) { $data[0] } else { $data }
}

function Get-CompareResult([string]$base, [string]$head) {
    $json = gh api "repos/{owner}/{repo}/compare/${base}...${head}" --jq '{count: (.files | length), files: ([.files[] | .filename, (.previous_filename // empty)] | unique)}'
    if ($LASTEXITCODE) { throw "Cannot read changed files for $base...$head" }
    $json | ConvertFrom-Json
}

function Test-CacheInvalidatingRun($run) {
    if ($run.event -eq 'push') { return $true }
    $comparison = $null
    if ($run.event -eq 'pull_request') {
        $pull = $run.pull_requests
        $pr = if ($pull) { @($pull)[0] } else { $null }
        if (!$pr -or !$pr.base -or !$pr.base.sha) {
            throw "Cannot determine base commit for pull request run $($run.id)"
        }
        $comparison = Get-CompareResult $pr.base.sha $run.head_sha
    } elseif ($run.event -eq 'merge_group') {
        $parentsJson = gh api "repos/{owner}/{repo}/git/commits/$($run.head_sha)" --jq '[.parents[].sha]'
        if ($LASTEXITCODE) { throw "Cannot read merge-group commit $($run.head_sha)" }
        $parents = @($parentsJson | ConvertFrom-Json)
        if (!$parents.Count) { throw "Cannot determine parents for merge-group run $($run.id)" }
        $comparison = Get-CompareResult $parents[0] $run.head_sha
    }
    if ($comparison) {
        if ($comparison.count -ge 300) { return $true }
        return @($comparison.files | Where-Object { $_ -and (Test-CacheInputPath $_) }).Count -gt 0
    }
    return $false
}

$run = if ($Plan) { Get-Content -Raw -LiteralPath $Plan | ConvertFrom-Json } else { Get-RunInfo $RunId }
if ($run.path -ne '.github/workflows/ci.yml' -or (!$Plan -and $run.status -ne 'completed')) {
    throw 'Select a completed CI run.'
}
$start = if ($run.run_attempt -gt 1) { $run.run_started_at } else { $run.created_at }
$cache = if ($Cache -eq 'cold' -or (!$Plan -and (Test-CacheInvalidatingRun $run))) { 'cold' } else { 'warm' }
$limit = if ($cache -eq 'cold') { 420 } elseif ($run.head_branch -eq 'main' -and $run.event -ne 'pull_request') { 180 } else { 120 }
if ($Plan) {
    "started=$(([DateTimeOffset]$start).ToUnixTimeSeconds())"
    "budget=$limit"
    "attempt=$($run.run_attempt)"
    return
}
$pages = Get-ApiData "$RunId/attempts/$($run.run_attempt)/jobs?per_page=100"
$jobs = @($pages | ForEach-Object { $_.jobs } | Where-Object { $_.conclusion -ne 'skipped' -and $_.started_at -and $_.completed_at })
$rows = foreach ($job in $jobs) {
    $setup = $job.steps | Where-Object { $_.name -eq 'Run ./.github/actions/setup-windows-rust' -and $_.conclusion -ne 'skipped' }
    [pscustomobject]@{
        Job = $job.name
        Queue = [int]($job.started_at - $job.created_at).TotalSeconds
        Setup = if ($setup) { [int]($setup.completed_at - $setup.started_at).TotalSeconds }
        Run = [int]($job.completed_at - $job.started_at).TotalSeconds
        Finish = [int]($job.completed_at - $start).TotalSeconds
        Result = $job.conclusion
    }
}
$peak = ($jobs | ForEach-Object {
    $time = $_.started_at
    $jobs.Where({ $_.started_at -le $time -and $_.completed_at -gt $time }).Count
} | Measure-Object -Maximum).Maximum
$total = ($rows | Measure-Object Run -Sum).Sum
$windows = ($jobs | Where-Object { $_.labels -like 'windows-*' } | ForEach-Object {
    ($_.completed_at - $_.started_at).TotalSeconds
} | Measure-Object -Sum).Sum
$wall = ($run.updated_at - $start).TotalSeconds
"CI #$($run.run_number) attempt $($run.run_attempt) $($run.head_sha) $cache"
"Wall $wall/$limit s | Windows $windows s | Job time $total s | Peak concurrency $peak | $($jobs.Count) jobs"
$rows | Sort-Object Finish -Descending | Format-Table -AutoSize
if ($run.conclusion -ne 'success' -or $wall -gt $limit) { exit 1 }
exit 0
