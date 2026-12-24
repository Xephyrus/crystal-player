# Crystal Player local quality gate
# Prefer PowerShell 7: pwsh -File .\scripts\check.ps1
# Usage: .\scripts\check.ps1 [-MpvSmoke]
#   -MpvSmoke additionally runs the opt-in real libmpv audio/video smoke tests.

param([switch]$MpvSmoke)

$ErrorActionPreference = 'Stop'

# Prefer in-repo target/; drop redirected CARGO_TARGET_DIR if present.
if ($env:CARGO_TARGET_DIR) {
    Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
}

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $root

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

if ($MpvSmoke) {
    Write-Host '== real libmpv smoke tests ==' -ForegroundColor Cyan
    . (Join-Path $PSScriptRoot 'setup-mpv-windows.ps1')
    $previousMpvSmoke = $env:CRYSTAL_MPV_SMOKE
    try {
        $env:CRYSTAL_MPV_SMOKE = '1'
        cargo test -p crystal-player-application --features crystal-player-engine/mpv --test mpv_runtime_smoke -- --nocapture
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo test -p crystal-player-ui --features crystal-player-engine/mpv --test video_runtime_smoke -- --nocapture
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } finally {
        if ($null -eq $previousMpvSmoke) {
            Remove-Item Env:CRYSTAL_MPV_SMOKE -ErrorAction SilentlyContinue
        } else {
            $env:CRYSTAL_MPV_SMOKE = $previousMpvSmoke
        }
    }
}

Write-Host 'All checks passed.' -ForegroundColor Green
