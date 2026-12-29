# SPDX-License-Identifier: Apache-2.0
param([string[]]$Paths, [string]$Warmup, [string[]]$UiHostRefs)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ci-cache-class.ps1')

$workloads = @{
    'engine-tests' = @{ stage = 'engine'; name = 'Engine & Tooling'; lineage = 'dev-engine' }
    'desktop-tests' = @{ stage = 'desktop'; name = 'Desktop & Setup'; lineage = 'dev-desktop' }
    'quality-workspace' = @{ stage = 'rust-quality'; name = 'Quality / Workspace'; lineage = 'quality-workspace' }
    'nsh-ui' = @{ stage = 'ui'; name = 'Desktop UI'; lineage = 'dev-ui' }
    'nsh-bytecode' = @{ stage = 'bindings'; name = 'Desktop Bindings'; lineage = 'dev-bytecode' }
    'release-engine' = @{ lineage = 'release-engine' }
    'release-desktop' = @{ lineage = 'release-desktop' }
}

if ($Warmup) {
    $task = $workloads[$Warmup]
    if (!$task) { throw "Unknown workload $Warmup" }
    "lineage=$($task.lineage)"
    "install_nsh=$(($Warmup -notin 'engine-tests','release-engine').ToString().ToLowerInvariant())"
    return
}

$cold = $env:CAIRN_COLD_RUN -eq 'true'
$diffFailed = $false
$event = $env:GITHUB_EVENT_NAME
$push = $event -eq 'push'
if (!$PSBoundParameters.ContainsKey('Paths') -and (($push -and $env:CAIRN_PUSH_BASE) -or $event -in 'pull_request','merge_group')) {
    $base = if ($push) { $env:CAIRN_PUSH_BASE } else { 'HEAD^1' }
    $diff = [Diagnostics.ProcessStartInfo]::new('git', "diff --name-only --no-renames -z $base HEAD --")
    $diff.WorkingDirectory = Split-Path -Parent $PSScriptRoot
    $diff.RedirectStandardOutput = $true
    $git = [Diagnostics.Process]::Start($diff)
    $files = $git.StandardOutput.ReadToEnd()
    $git.WaitForExit()
    if ($git.ExitCode) {
        if ($event -ne 'merge_group') { throw "Cannot classify $event changes" }
        $Paths = @()
        $diffFailed = $true
    } else {
        $Paths = $files.Split([char]0, [StringSplitOptions]::RemoveEmptyEntries)
    }
}

$coordinate = $push -and ('CHANGELOG.md' -cin $Paths -or 'desktop/nsh.json' -cin $Paths)
$native = @($Paths | Where-Object { Test-CacheInputPath $_ }).Count -gt 0
$cold = $cold -or $diffFailed -or $native -or ($push -and !$Paths.Count)

$work = [Collections.Generic.HashSet[string]]::new()
foreach ($path in $Paths) {
    switch -CaseSensitive -Regex ($path) {
        '(^docs/|^\.agents/|^\.codegraph/|^\.github/ISSUE_TEMPLATE/|^skills-lock\.json$|\.md$)' { continue }
        '^\.github/workflows/(cache-gc|forge-warmup|release-coordinator|mutants|ota)\.yml$' { [void]$work.Add('workflow'); continue }
        '^desktop/tests/' { [void]$work.Add('ui'); continue }
        '^crates/(cairn-cli|cairn-content|cairn-ntfs|cairn-service|cairn-worker)/' { [void]$work.Add('engine'); continue }
        default { [void]$work.Add('full') }
    }
}

$full = !$Paths.Count -or $work.Contains('full') -or ($push -and $native)
$rust = $full -or $work.Contains('engine')
$ui = $full -or $work.Contains('ui')
$stages = @(
    if ($rust) {
        $workloads['quality-workspace']
    } elseif ($work.Contains('workflow')) {
        @{ stage = 'automation'; name = 'Repository & Workflow Checks'; lineage = 'dev-engine' }
    } elseif ($ui) {
        @{ stage = 'repository'; name = 'Repository Gates'; lineage = 'dev-engine' }
    } else {
        @{ stage = 'docs'; name = 'Documentation Gates'; lineage = 'dev-engine' }
    }
)

$reference = $env:GITHUB_EVENT_NAME -eq 'pull_request' -or $env:CAIRN_COLD_RUN -eq 'true' -or $env:CAIRN_REFERENCE_RUN -eq 'true'
$tests = @(
    if ($rust) {
        $workloads['engine-tests'] + @{ inventory = $reference }
        $workloads['desktop-tests'] + @{ inventory = $reference; wrapper = $reference }
    }
)

$splitUi = $ui -and $env:GITHUB_REF -ne 'refs/heads/main' -and $env:CAIRN_COLD_RUN -ne 'true'
if ($splitUi -and $cold) {
    if ($event -eq 'pull_request' -and !$PSBoundParameters.ContainsKey('Paths')) {
        $key = (& "$PSScriptRoot/native-input.ps1" -Lineage dev-ui | ConvertFrom-Json).key
        $UiHostRefs = gh api "repos/$env:GITHUB_REPOSITORY/actions/caches?key=$key" --jq '.actions_caches[].ref'
        if ($LASTEXITCODE) { throw 'Cannot read the NSH host cache scopes' }
    }
    $splitUi = $env:GITHUB_REF -cin $UiHostRefs -or "refs/heads/$env:GITHUB_BASE_REF" -cin $UiHostRefs
}
$desktopJobs = @(
    if ($splitUi) {
        foreach ($suite in @(
            @{ stage = 'headless'; name = 'Headless'; parts = 2 }
            @{ stage = 'windows'; name = 'Win32'; parts = 3 }
        )) {
            foreach ($part in 1..$suite.parts) {
                $job = $workloads['nsh-ui'].Clone()
                $job.stage = $suite.stage
                $job.shard = "$part/$($suite.parts)"
                $job.name = "Desktop UI / $($suite.name) ($($job.shard))"
                $job.publish = 'false'
                $job
            }
        }
    } elseif ($ui) {
        $workloads['nsh-ui']
    }
    if ($ui -and !$rust) { $workloads['nsh-bytecode'] }
)
"rust=$($rust.ToString().ToLowerInvariant())"
"coordinate=$($coordinate.ToString().ToLowerInvariant())"
"verify=$(ConvertTo-Json -InputObject $stages -Compress)"
"tests=$(ConvertTo-Json -InputObject $tests -Compress)"
"desktop_jobs=$(ConvertTo-Json -InputObject $desktopJobs -Compress)"
"cache=$(if ($cold) { 'cold' } else { 'warm' })"
