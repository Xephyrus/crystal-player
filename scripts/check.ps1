# Crystal Player local quality gate
# Prefer PowerShell 7: pwsh -File .\scripts\check.ps1
# Usage: .\scripts\check.ps1 [-MpvSmoke] [-UiSmoke]
#   -MpvSmoke additionally runs the opt-in real libmpv audio / video-track smoke.
#   -UiSmoke  additionally runs the real HWND video-embedding smoke. This opens
#             a GPU video surface and is manual-only: it has caused DWM/taskbar
#             composition glitches on some Windows GPU setups. Save your work first.

param([switch]$MpvSmoke, [switch]$UiSmoke)

$ErrorActionPreference = 'Stop'

# Prefer in-repo target/; drop redirected CARGO_TARGET_DIR if present.
if ($env:CARGO_TARGET_DIR) {
    Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
}

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $root

function Invoke-CargoTestWithTimeout {
    param(
        [string] $Label,
        [string[]] $CargoArgs,
        [int] $TimeoutSeconds = 180
    )
    $cargo = (Get-Command cargo -ErrorAction Stop).Source
    $process = Start-Process -FilePath $cargo -ArgumentList $CargoArgs -NoNewWindow -PassThru
    if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
        Write-Host "!! $Label timed out after ${TimeoutSeconds}s; terminating its process tree." -ForegroundColor Red
        try { $process.Kill($true) } catch {}
        try { [void]$process.WaitForExit(5000) } catch {}
        return 124
    }
    $process.WaitForExit()
    return $process.ExitCode
}

Write-Host '== cargo fmt --check ==' -ForegroundColor Cyan
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host '== cargo check ==' -ForegroundColor Cyan
cargo check --workspace --all-targets
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host '== cargo clippy ==' -ForegroundColor Cyan
cargo clippy --workspace --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host '== cargo clippy (mpv feature, type-check only) ==' -ForegroundColor Cyan
cargo clippy --workspace --all-targets --features crystal-player-app/mpv -- -D warnings
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host '== cargo test ==' -ForegroundColor Cyan
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ($MpvSmoke -or $UiSmoke) {
    Write-Host '== real libmpv smoke tests ==' -ForegroundColor Cyan
    . (Join-Path $PSScriptRoot 'setup-mpv-windows.ps1')
    $previousMpvSmoke = $env:CRYSTAL_MPV_SMOKE
    try {
        $env:CRYSTAL_MPV_SMOKE = '1'
        if ($MpvSmoke) {
            # Headless `vo=null` application smoke: safe for the default gate.
            $code = Invoke-CargoTestWithTimeout -Label 'application mpv smoke' -CargoArgs @(
                'test', '-p', 'crystal-player-application',
                '--features', 'crystal-player-engine/mpv',
                '--test', 'mpv_runtime_smoke', '--', '--nocapture'
            ) -TimeoutSeconds 240
            if ($code -ne 0) { exit $code }
        }
        if ($UiSmoke) {
            Write-Host '!! UI video smoke opens a real GPU video surface. It is manual-only and can leave DWM/taskbar glitches on some drivers; save your work and expect to sign out if it hangs.' -ForegroundColor Yellow
            # Bound the smoke process so an interrupted run cannot hang or leave
            # resources alive indefinitely.
            $code = Invoke-CargoTestWithTimeout -Label 'UI video smoke' -CargoArgs @(
                'test', '-p', 'crystal-player-ui',
                '--features', 'crystal-player-engine/mpv',
                '--test', 'video_runtime_smoke', '--', '--nocapture'
            ) -TimeoutSeconds 120
            if ($code -ne 0) { exit $code }
        }
    } finally {
        if ($null -eq $previousMpvSmoke) {
            Remove-Item Env:CRYSTAL_MPV_SMOKE -ErrorAction SilentlyContinue
        } else {
            $env:CRYSTAL_MPV_SMOKE = $previousMpvSmoke
        }
    }
}

Write-Host 'All checks passed.' -ForegroundColor Green
