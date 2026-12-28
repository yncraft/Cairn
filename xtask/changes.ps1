# SPDX-License-Identifier: Apache-2.0
param([string[]]$Paths, [string]$Warmup)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ci-cache-class.ps1')

$workloads = @{
    'engine-tests' = @{ stage = 'engine'; name = 'Engine & Tooling'; lineage = 'dev-engine' }
    'desktop-tests' = @{ stage = 'desktop'; name = 'Desktop & Setup'; lineage = 'dev-desktop' }
    'quality-workspace' = @{ stage = 'rust-quality'; name = 'Quality / Workspace'; lineage = 'quality-workspace' }
    'nsh-ui' = @{ stage = 'ui'; name = 'Desktop UI'; lineage = 'dev-ui' }
    'nsh-bindings' = @{ stage = 'bindings'; name = 'Desktop Bindings'; lineage = 'dev-bytecode' }
    'nsh-bytecode' = @{ lineage = 'dev-bytecode' }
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
if (!$PSBoundParameters.ContainsKey('Paths') -and $event -eq 'push') {
    $cold = $true
    $Paths = @()
} elseif (!$PSBoundParameters.ContainsKey('Paths') -and @('pull_request', 'merge_group') -contains $event) {
    $diff = [Diagnostics.ProcessStartInfo]::new('git', 'diff --name-only --no-renames -z HEAD^1 HEAD --')
    $diff.WorkingDirectory = Split-Path -Parent $PSScriptRoot
    $diff.RedirectStandardOutput = $true
    $git = [Diagnostics.Process]::Start($diff)
    $files = $git.StandardOutput.ReadToEnd()
    $git.WaitForExit()
    if ($git.ExitCode) {
        if ($event -eq 'pull_request') { throw 'Cannot classify the pull request merge' }
        $Paths = @()
        $diffFailed = $true
    } else {
        $Paths = $files.Split([char]0, [StringSplitOptions]::RemoveEmptyEntries)
    }
}

if ($diffFailed -or @($Paths | Where-Object { Test-CacheInputPath $_ }).Count) { $cold = $true }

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

$full = !$Paths.Count -or $work.Contains('full')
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

$desktop = @(
    if ($ui) {
        $workloads['nsh-ui']
        if (!$rust) { $workloads['nsh-bindings'] }
    }
)
$splitUi = $ui -and !$cold -and $env:GITHUB_REF -notlike 'refs/heads/main'
$desktopJobs = @(
    if ($splitUi) {
        foreach ($part in 1, 2) {
            $headless = $workloads['nsh-ui'].Clone()
            $headless.stage = 'headless'
            $headless.name = "Desktop UI / Headless ($part/2)"
            $headless.shard = "$part/2"
            $headless.publish = 'false'
            $headless
        }
        $windows = $workloads['nsh-ui'].Clone()
        $windows.stage = 'windows'
        $windows.name = 'Desktop UI / Win32'
        $windows.publish = 'false'
        $windows
    } elseif ($ui) {
        $workloads['nsh-ui']
    }
    if ($ui -and !$rust) { $workloads['nsh-bindings'] }
)
"rust=$($rust.ToString().ToLowerInvariant())"
"verify=$(ConvertTo-Json -InputObject $stages -Compress)"
"tests=$(ConvertTo-Json -InputObject $tests -Compress)"
"desktop=$(ConvertTo-Json -InputObject $desktop -Compress)"
"desktop_jobs=$(ConvertTo-Json -InputObject $desktopJobs -Compress)"
"cache=$(if ($cold) { 'cold' } else { 'warm' })"
