# Prepare a Windows PowerShell session for Crystal Player builds with --features mpv.
#
# Run in the CURRENT pwsh session (dot-source) so PATH/LIB changes are kept:
#   . .\scripts\setup-mpv-windows.ps1
#
# Running via `pwsh -File .\scripts\setup-mpv-windows.ps1` still verifies the
# prerequisites, but its environment changes stay in that child process only.
#
# This script does NOT download libmpv automatically (URLs/mirrors change).
# An MSVC build with --features mpv needs both:
#   * the runtime DLL (mpv-2.dll / libmpv-2.dll / ...), visible via PATH
#   * the import library (mpv.lib / mpv-2.lib / libmpv.lib / ...), visible via LIB
# The script verifies both, adds their directories to PATH/LIB, and prints the
# cargo command to run the app with the real backend.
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

function Test-LibMpvImportLibraryName([string]$Name) {
    return @(
        'mpv.lib',
        'mpv-2.lib',
        'mpv-1.lib',
        'libmpv.lib',
        'libmpv-2.lib',
        'libmpv-1.lib'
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
  2) Place a libmpv dev package under third_party\mpv\ (DLL + import library)
  3) Set MPV_LIBRARY_DIR to the folder that contains the DLL

Then re-run this script in the CURRENT pwsh session:
  . .\scripts\setup-mpv-windows.ps1
  cargo run -p crystal-player-app --features mpv
'@ -ForegroundColor Yellow
    if ($MyInvocation.InvocationName -eq '.') { return }
    exit 1
}

$dir = $found.DirectoryName
Write-Host ("Found {0}" -f $found.FullName) -ForegroundColor Green

# The DLL may sit next to the import library, or in a sibling lib/lib64 folder.
$libCandidates = @($dir)
foreach ($base in $candidates) {
    if (-not (Test-Path -LiteralPath $base)) { continue }
    $libCandidates += $base
    $libCandidates += (Join-Path $base 'lib')
    $libCandidates += (Join-Path $base 'lib64')
}
if ($env:LIB) {
    $libCandidates += ($env:LIB -split ';') | Where-Object { $_ -and (Test-Path -LiteralPath $_) }
}

$foundLib = $null
foreach ($libDirCandidate in ($libCandidates | Select-Object -Unique)) {
    if (-not (Test-Path -LiteralPath $libDirCandidate -PathType Container)) { continue }
    $lib = Get-ChildItem -LiteralPath $libDirCandidate -File -ErrorAction SilentlyContinue |
        Where-Object { Test-LibMpvImportLibraryName $_.Name } |
        Select-Object -First 1
    if ($lib) {
        $foundLib = $lib
        break
    }
}

if (-not $foundLib) {
    Write-Host @'
Found the libmpv DLL, but no MSVC import library (mpv.lib / libmpv.lib).

libmpv2-sys links with `mpv.lib`; a DLL alone is not enough for MSVC link.exe
(the build would fail with LNK1181: cannot open input file "mpv.lib").
Put the import library next to the DLL or under a lib/ folder, set MPV_SOURCE
to a libmpv dev package, or add its folder to LIB, then re-run this script.
'@ -ForegroundColor Yellow
    if ($MyInvocation.InvocationName -eq '.') { return }
    exit 1
}

if ($env:PATH -notlike ("*{0}*" -f $dir)) {
    $env:PATH = "$dir;$env:PATH"
    Write-Host "Prepended DLL directory to PATH." -ForegroundColor Cyan
}

$libDir = $foundLib.DirectoryName
if ($env:LIB -notlike ("*{0}*" -f $libDir)) {
    $env:LIB = if ($env:LIB) { "$libDir;$env:LIB" } else { $libDir }
    Write-Host "Prepended import-library directory to LIB." -ForegroundColor Cyan
}

Write-Host ("Found {0}" -f $foundLib.FullName) -ForegroundColor Green

if ($MyInvocation.InvocationName -ne '.') {
    Write-Host ""
    Write-Host "NOTE: If this script was launched via 'pwsh -File' those PATH/LIB changes only apply to the child process." -ForegroundColor Yellow
    Write-Host "      To keep them in your shell, dot-source it instead: . .\scripts\setup-mpv-windows.ps1" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "Run Crystal Player with libmpv:" -ForegroundColor Cyan
Write-Host "  cargo run -p crystal-player-app --features mpv"
Write-Host ""
Write-Host "Demo media path (Load Demo): resources\demo\sample.wav"
