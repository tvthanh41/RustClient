<#
.SYNOPSIS
  Snapshots pre-repair baselines and computes relative-path unified repair diffs for Step 4 without printing diff bodies to stdout.
.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .agents/skills/auto-task-doc-reviewer-v2/scripts/repair-snapshot.ps1 -Mode save -WorkDir .agents/tmp/doc-review-v2/TASK-15-45 -Round 1 -Files docs/tasks/FEAT-15/Task-15-45-01.md,docs/tasks/FEAT-15/Task-15-45-02.md
  powershell -NoProfile -ExecutionPolicy Bypass -File .agents/skills/auto-task-doc-reviewer-v2/scripts/repair-snapshot.ps1 -Mode diff -WorkDir .agents/tmp/doc-review-v2/TASK-15-45 -Round 1
#>
param(
    [Parameter(Mandatory = $true)][ValidateSet('save', 'diff')][string]$Mode,
    [Parameter(Mandatory = $true)][string]$WorkDir,
    [Parameter(Mandatory = $true)][int]$Round,
    [string[]]$Files = @(),
    [string[]]$Exclude = @()
)
$ErrorActionPreference = 'Stop'
$utf8NoBom = New-Object Text.UTF8Encoding($false)
$root = (git rev-parse --show-toplevel).Trim()
Set-Location $root
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$WorkDir = ($WorkDir -replace '\\', '/').TrimEnd('/')
$baseDir = "$WorkDir/baseline-r$Round"
$manifestPath = "$baseDir/manifest.txt"
$statusPath = "$baseDir/git-status-before.txt"
$diffOutPath = "$WorkDir/repair-diff-r$Round.txt"

function Normalize-Rel([string]$p) {
    (($p -replace '\\', '/').Trim()) -replace '^\./', ''
}

function Get-DirtyDocPaths([string[]]$excludeList) {
    $ex = @($excludeList | ForEach-Object { Normalize-Rel $_ })
    $lines = @(git status --short --untracked-files=all -- docs)
    $res = New-Object System.Collections.Generic.List[string]
    foreach ($l in $lines) {
        if ($l.Length -lt 4) { continue }
        $p = $l.Substring(3).Trim().Trim('"')
        if ($p -match ' -> (.+)$') { $p = $Matches[1].Trim().Trim('"') }
        $p = Normalize-Rel $p
        if ($ex -notcontains $p) { $res.Add($p) }
    }
    return @($res | Sort-Object -Unique)
}

if ($Mode -eq 'save') {
    if (Test-Path $baseDir) { Remove-Item -Recurse -Force $baseDir }
    New-Item -ItemType Directory -Force $baseDir | Out-Null

    $statusLines = @(git status --short --untracked-files=all)
    [IO.File]::WriteAllLines((Join-Path $root $statusPath), $statusLines, $utf8NoBom)

    $targets = if ($Files.Count -gt 0) {
        @($Files | ForEach-Object { Normalize-Rel $_ } | Where-Object { $_ } | Sort-Object -Unique)
    } else {
        Get-DirtyDocPaths $Exclude
    }

    $saved = 0
    foreach ($rel in $targets) {
        $src = Join-Path $root $rel
        if (Test-Path $src -PathType Leaf) {
            $dst = Join-Path (Join-Path $root $baseDir) $rel
            New-Item -ItemType Directory -Force (Split-Path $dst -Parent) | Out-Null
            Copy-Item -LiteralPath $src -Destination $dst -Force
            $saved++
        }
    }
    [IO.File]::WriteAllLines((Join-Path $root $manifestPath), $targets, $utf8NoBom)
    Write-Output "SAVED: $baseDir ($saved/$($targets.Count) files)"
    exit 0
}

# Mode -eq 'diff'
if (-not (Test-Path $baseDir)) { throw "Baseline directory missing: $baseDir" }
$tracked = if (Test-Path $manifestPath) { @([IO.File]::ReadAllLines((Join-Path $root $manifestPath), [Text.Encoding]::UTF8) | Where-Object { $_ }) } else { @() }
$currentDirty = Get-DirtyDocPaths $Exclude
$allPaths = @($tracked + $currentDirty | Sort-Object -Unique)

$emptyFile = Join-Path (Join-Path $root $baseDir) '_empty.tmp'
[IO.File]::WriteAllText($emptyFile, '', $utf8NoBom)

$chunks = New-Object System.Collections.Generic.List[string]
$changed = New-Object System.Collections.Generic.List[string]

foreach ($rel in $allPaths) {
    $before = Join-Path (Join-Path $root $baseDir) $rel
    $after = Join-Path $root $rel
    $hasBefore = Test-Path $before -PathType Leaf
    $hasAfter = Test-Path $after -PathType Leaf
    if (-not $hasBefore -and -not $hasAfter) { continue }

    $lhs = if ($hasBefore) { $before } else { $emptyFile }
    $rhs = if ($hasAfter) { $after } else { $emptyFile }
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $raw = @(& git -c core.safecrlf=false diff --no-index --unified=2 -- $lhs $rhs 2>$null)
    $rc = $LASTEXITCODE
    $ErrorActionPreference = $prevEap
    if ($rc -eq 0) { continue }
    if ($rc -gt 1) { throw "git diff failed (exit $rc) for $rel" }

    $changed.Add($rel)
    $aHdr = if ($hasBefore) { "a/$rel" } else { '/dev/null' }
    $bHdr = if ($hasAfter) { "b/$rel" } else { '/dev/null' }
    $chunks.Add("diff --git a/$rel b/$rel")
    foreach ($line in $raw) {
        if ($line -like 'diff --git *') { continue }
        if ($line -like '--- *') { $chunks.Add("--- $aHdr"); continue }
        if ($line -like '+++ *') { $chunks.Add("+++ $bHdr"); continue }
        $chunks.Add($line)
    }
}

Remove-Item -Force $emptyFile -ErrorAction SilentlyContinue

if ($changed.Count -eq 0) {
    if (Test-Path $diffOutPath) { Remove-Item -Force $diffOutPath }
    Write-Output "DIFF: NO_CHANGES"
    Write-Output "CHANGED_FILES: None"
    exit 0
}

[IO.File]::WriteAllLines((Join-Path $root $diffOutPath), $chunks, $utf8NoBom)
Write-Output "DIFF: $diffOutPath ($($chunks.Count) lines)"
Write-Output "CHANGED_FILES: $($changed -join ', ')"
