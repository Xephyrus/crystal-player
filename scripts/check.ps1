# Crystal Player local quality gate
# Prefer PowerShell 7: pwsh -File .\scripts\check.ps1
# Usage: .\scripts\check.ps1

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

Write-Host 'All checks passed.' -ForegroundColor Green
