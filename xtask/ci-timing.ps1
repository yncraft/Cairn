# SPDX-License-Identifier: Apache-2.0
param(
    [Parameter(Mandatory, ParameterSetName='Report', Position=0)][long]$RunId,
    [Parameter(Position=1)][ValidateSet('warm','cold')][string]$Cache,
    [Parameter(Mandatory, ParameterSetName='Plan')][string]$Plan
)
$ErrorActionPreference = 'Stop'

function Get-ApiData([string]$path) {
    $json = gh api "repos/{owner}/{repo}/actions/runs/$path" --paginate --slurp
    if ($LASTEXITCODE) { throw "Cannot read Actions run $RunId" }
    $json | ConvertFrom-Json
}

function Get-RunInfo([long]$runId) {
    $data = Get-ApiData $runId
    if ($data -is [array]) { $data[0] } else { $data }
}

$run = if ($Plan) { Get-Content -Raw -LiteralPath $Plan | ConvertFrom-Json } else { Get-RunInfo $RunId }
if ($run.path -ne '.github/workflows/ci.yml' -or (!$Plan -and $run.status -ne 'completed')) {
    throw 'Select a completed CI run.'
}
$start = if ($run.run_attempt -gt 1) { $run.run_started_at } else { $run.created_at }
$warmLimit = if ($run.head_branch -eq 'main' -and $run.event -ne 'pull_request') { 180 } else { 120 }
$coldLimit = 420
if ($Plan) {
    "started=$(([DateTimeOffset]$start).ToUnixTimeSeconds())"
    "budget=$(if ($Cache -eq 'cold') { $coldLimit } else { $warmLimit })"
    "attempt=$($run.run_attempt)"
    return
}
$pages = Get-ApiData "$RunId/attempts/$($run.run_attempt)/jobs?per_page=100"
$jobs = @($pages | ForEach-Object { $_.jobs } | Where-Object { $_.conclusion -ne 'skipped' -and $_.started_at -and $_.completed_at })
$budgets = @($jobs.steps | ForEach-Object {
    if ($_.name -match '^Check elapsed time \((\d+) s\)$') { [int]$Matches[1] }
} | Sort-Object -Unique)
if ($budgets.Count -eq 1) {
    $limit = $budgets[0]
    if ($Cache -eq 'warm') { $limit = [Math]::Min($limit, $warmLimit) }
} elseif (!$budgets.Count -and $Cache) {
    $limit = if ($Cache -eq 'cold') { $coldLimit } else { $warmLimit }
} else {
    throw 'Expected one CI budget for this attempt. Specify warm or cold for runs without a recorded budget.'
}
$cache = if ($limit -eq $coldLimit) { 'cold' } else { 'warm' }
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
