# SPDX-License-Identifier: Apache-2.0
param([string[]]$Paths, [string]$Warmup, [string[]]$UiHostRefs)
$ErrorActionPreference = 'Stop'

$workloads = @{
    'engine-tests' = @{ stage = 'engine'; name = 'Engine & Tooling'; lineage = 'dev-engine' }
    'desktop-tests' = @{ stage = 'desktop'; name = 'Desktop & Setup'; lineage = 'dev-desktop' }
    'quality-workspace' = @{ stage = 'rust-quality'; lineage = 'quality-workspace'; bundles = $true }
    'nsh-ui' = @{ stage = 'ui'; name = 'Desktop UI'; lineage = 'dev-ui' }
    'nsh-bytecode' = @{ stage = 'bindings'; name = 'Desktop Bindings'; lineage = 'dev-bytecode' }
    'release-engine' = @{ lineage = 'release-engine' }
    'release-desktop' = @{ lineage = 'release-desktop'; bundles = $true }
}

if ($Warmup) {
    $task = $workloads[$Warmup]
    if (!$task) { throw "Unknown workload $Warmup" }
    "lineage=$($task.lineage)"
    "bundles=$(([bool]$task.bundles).ToString().ToLowerInvariant())"
    "install_nsh=$(($Warmup -notin 'engine-tests','release-engine').ToString().ToLowerInvariant())"
    return
}

$cold = $env:CAIRN_COLD_RUN -eq 'true'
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
    } else {
        $Paths = $files.Split([char]0, [StringSplitOptions]::RemoveEmptyEntries)
    }
}

$coordinate = $push -and ('CHANGELOG.md' -cin $Paths -or 'desktop/nsh.json' -cin $Paths)
. (Join-Path $PSScriptRoot 'native-sources.ps1')
$native = @($Paths | Where-Object { Test-NativeInput $_ }).Count -gt 0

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

$full = $cold -or !$Paths.Count -or $work.Contains('full') -or ($push -and ($native -or $work.Contains('engine')))
$rust = $full -or $work.Contains('engine')
$ui = $full -or $work.Contains('ui')
$quality = if ($rust) {
    $workloads['quality-workspace']
} elseif ($work.Contains('workflow')) {
    @{ stage = 'automation'; lineage = 'dev-engine' }
} elseif ($ui) {
    @{ stage = 'repository'; lineage = 'dev-engine' }
} else {
    @{ stage = 'docs'; lineage = 'dev-engine' }
}

$reference = $event -eq 'pull_request' -or $cold -or $env:CAIRN_REFERENCE_RUN -eq 'true'
$tests = @(
    if ($rust) {
        $workloads['engine-tests'] + @{ inventory = $reference }
        $workloads['desktop-tests'] + @{ inventory = $reference; wrapper = $reference }
    }
)

$splitUi = $ui -and $event -eq 'pull_request' -and !$cold
if ($splitUi) {
    if (!$PSBoundParameters.ContainsKey('Paths')) {
        $key = (& "$PSScriptRoot/native-input.ps1" -Lineage dev-ui | ConvertFrom-Json).key
        $UiHostRefs = gh api "repos/$env:GITHUB_REPOSITORY/actions/caches?key=$key" --paginate --jq '.actions_caches[].ref'
        if ($LASTEXITCODE) { throw 'Cannot read the NSH host cache scopes' }
    }
    $splitUi = $env:GITHUB_REF -cin $UiHostRefs -or "refs/heads/$env:GITHUB_BASE_REF" -cin $UiHostRefs
}
$desktopJobs = @(
    if ($splitUi) {
        $parts = 2
        foreach ($part in 1..$parts) {
            $job = $workloads['nsh-ui'].Clone()
            $job.shard = "$part/$parts"
            $job.name = "Desktop UI ($($job.shard))"
            $job.publish = 'false'
            $job
        }
    } elseif ($ui) {
        $workloads['nsh-ui']
    }
    if ($ui -and !$rust) { $workloads['nsh-bytecode'] }
)
"rust=$($rust.ToString().ToLowerInvariant())"
"coordinate=$($coordinate.ToString().ToLowerInvariant())"
"quality=$(ConvertTo-Json -InputObject $quality -Compress)"
"tests=$(ConvertTo-Json -InputObject $tests -Compress)"
"desktop_jobs=$(ConvertTo-Json -InputObject $desktopJobs -Compress)"
$cache = if ($cold) { 'cold' } elseif ($ui -and $native -and !$splitUi) { 'native' } else { 'warm' }
"cache=$cache"
