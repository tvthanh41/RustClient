<#
.SYNOPSIS
    Stress-runs a headless wgpu test binary multiple times to detect intermittent teardown crashes.
.DESCRIPTION
    Compiles the specified Cargo test target once via `cargo test --no-run --message-format=json`,
    locates the compiled executable, and executes it for the requested number of iterations.
    Compatible with Windows PowerShell 5.1.
#>
[CmdletBinding()]
param(
    [int]$Iterations = 300,
    [string]$Package = 'jx2-render',
    [string]$TestTarget = 'terrain_tests',
    [switch]$KeepBackendEnv
)

if ($Iterations -lt 1) {
    Write-Error "Iterations must be >= 1 (got $Iterations)."
    exit 1
}

$hadBackendEnv = Test-Path Env:WGPU_BACKEND
$priorBackendEnv = $null
if ($hadBackendEnv) {
    $priorBackendEnv = $env:WGPU_BACKEND
}

$passed = 0
$failed = 0

try {
    if (-not $KeepBackendEnv) {
        Remove-Item Env:WGPU_BACKEND -ErrorAction SilentlyContinue
    }

    Write-Host "Building test target '$TestTarget' in package '$Package'..."
    $jsonLines = & cargo test -p $Package --test $TestTarget --no-run --message-format=json
    $cargoExit = $LASTEXITCODE
    if ($cargoExit -ne 0) {
        $hex = '0x{0:X8}' -f $cargoExit
        Write-Error "cargo test --no-run failed with exit code $cargoExit ($hex)."
        exit 1
    }

    $exePath = $null
    foreach ($line in $jsonLines) {
        if ([string]::IsNullOrWhiteSpace($line)) {
            continue
        }
        $msg = $null
        try {
            $msg = $line | ConvertFrom-Json -ErrorAction Stop
        } catch {
            continue
        }
        if ($msg.reason -eq 'compiler-artifact' -and
            $null -ne $msg.target -and
            $msg.target.name -eq $TestTarget -and
            -not [string]::IsNullOrWhiteSpace($msg.executable)) {
            $exePath = $msg.executable
        }
    }

    if ([string]::IsNullOrWhiteSpace($exePath) -or -not (Test-Path -LiteralPath $exePath)) {
        Write-Error "Could not locate compiled test executable for target '$TestTarget' in package '$Package'."
        exit 1
    }

    Write-Host "Stress-running '$exePath' for $Iterations iterations (WGPU_BACKEND='$($env:WGPU_BACKEND)')..."

    for ($i = 1; $i -le $Iterations; $i++) {
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        $output = & $exePath 2>&1
        $exitCode = $LASTEXITCODE
        $ErrorActionPreference = $prevEap
        if ($exitCode -eq 0) {
            $passed++
        } else {
            $failed++
            $hex = '0x{0:X8}' -f $exitCode
            Write-Host ("[{0}/{1}] FAIL exit={2} ({3})" -f $i, $Iterations, $exitCode, $hex)
            if ($output) {
                $output | ForEach-Object { Write-Host ("  {0}" -f $_) }
            }
        }

        if (($i % 50) -eq 0 -or $i -eq $Iterations) {
            Write-Host ("Progress: {0}/{1} (passed={2}, failed={3})" -f $i, $Iterations, $passed, $failed)
        }
    }

    Write-Host ("Summary: {0}/{1}/{2} (pass/fail/total)" -f $passed, $failed, $Iterations)
    if ($failed -gt 0) {
        exit 1
    }
    exit 0
} finally {
    if (-not $KeepBackendEnv) {
        if ($hadBackendEnv) {
            $env:WGPU_BACKEND = $priorBackendEnv
        } else {
            Remove-Item Env:WGPU_BACKEND -ErrorAction SilentlyContinue
        }
    }
}
