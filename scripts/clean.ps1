# Remove local Cargo build artifacts for this workspace.
# Prefer PowerShell 7: pwsh -File .\scripts\clean.ps1
#
# If files are locked (rust-analyzer / running app), stop them first or close the IDE lock.

$ErrorActionPreference = 'Stop'

if ($env:CARGO_TARGET_DIR) {
    Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
}

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $root

function Get-DirSizeMB([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return 0 }
    $sum = (Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction SilentlyContinue |
        Measure-Object -Property Length -Sum).Sum
    if ($null -eq $sum) { return 0 }
    return [math]::Round($sum / 1MB, 1)
}

$before = Get-DirSizeMB (Join-Path $root 'target')
Write-Host ("target before: {0} MB" -f $before) -ForegroundColor Cyan

if (Get-Command cargo -ErrorAction SilentlyContinue) {
    cargo clean
}

$target = Join-Path $root 'target'
if (Test-Path -LiteralPath $target) {
    $trashName = 'target.to_delete_' + [guid]::NewGuid().ToString('N').Substring(0, 8)
    $trash = Join-Path $root $trashName
    Rename-Item -LiteralPath $target -NewName $trashName -Force
    Remove-Item -LiteralPath $trash -Recurse -Force -ErrorAction Continue
}

$after = Get-DirSizeMB (Join-Path $root 'target')
Write-Host ("target after:  {0} MB" -f $after) -ForegroundColor Green

if (Test-Path -LiteralPath (Join-Path $root 'target')) {
    Write-Host 'Warning: some files remain locked. Stop rust-analyzer / running binaries and re-run.' -ForegroundColor Yellow
    exit 1
}
