# Prepare a Windows shell for Crystal Player builds with --features mpv.
# Prefer PowerShell 7: pwsh -File .\scripts\setup-mpv-windows.ps1
#
# This script does NOT download libmpv automatically (URLs/mirrors change).
# It verifies that a libmpv DLL is visible on PATH / common install locations
# and prints the cargo command to run the app with the real backend.
#
# License note: stock mpv builds are often GPLv2+. LGPL libmpv builds exist when
# mpv is compiled with -Dgpl=false. Respect upstream licenses when redistributing.

$ErrorActionPreference = 'Stop'

function Test-LibMpvName([string]$Name) {
    return @(
        'mpv-2.dll',
        'libmpv-2.dll',
        'mpv-1.dll',
        'libmpv-1.dll'
    ) -contains $Name
}

$candidates = @()
if ($env:MPV_LIBRARY_DIR) {
    $candidates += $env:MPV_LIBRARY_DIR
}
if ($env:MPV_SOURCE) {
    $candidates += (Join-Path $env:MPV_SOURCE '64')
    $candidates += $env:MPV_SOURCE
}

$pathDirs = ($env:PATH -split ';') | Where-Object { $_ -and (Test-Path -LiteralPath $_) }
$candidates += $pathDirs
$candidates += @(
    'C:\Program Files\mpv'
    'C:\mpv'
    (Join-Path $env:LOCALAPPDATA 'mpv')
    (Join-Path $PSScriptRoot '..\third_party\mpv')
)

$found = $null
foreach ($dir in ($candidates | Select-Object -Unique)) {
    if (-not (Test-Path -LiteralPath $dir)) { continue }
    $dll = Get-ChildItem -LiteralPath $dir -File -ErrorAction SilentlyContinue |
        Where-Object { Test-LibMpvName $_.Name } |
        Select-Object -First 1
    if ($dll) {
        $found = $dll
        break
    }
}

if (-not $found) {
    Write-Host @'
libmpv DLL was not found on PATH or common locations.

Install options (pick one):
  1) Scoop:  scoop install mpv
  2) Place a libmpv build under third_party\mpv\ (mpv-2.dll or libmpv-2.dll)
  3) Set MPV_LIBRARY_DIR to the folder that contains the DLL

Then re-run this script, or:
  $env:PATH = "<dll-folder>;$env:PATH"
  cargo run -p crystal-player-app --features mpv
'@ -ForegroundColor Yellow
    exit 1
}

$dir = $found.DirectoryName
Write-Host ("Found {0}" -f $found.FullName) -ForegroundColor Green

if ($env:PATH -notlike ("*{0}*" -f $dir)) {
    $env:PATH = "$dir;$env:PATH"
    Write-Host "Prepended DLL directory to PATH for this session." -ForegroundColor Cyan
}

Write-Host ""
Write-Host "Run Crystal Player with libmpv:" -ForegroundColor Cyan
Write-Host "  cargo run -p crystal-player-app --features mpv"
Write-Host ""
Write-Host "Demo media path (Load Demo): resources\demo\sample.wav"
