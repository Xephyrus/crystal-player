#Requires -Version 7
<#
.SYNOPSIS
  Builds and stages a Windows x64 Crystal Player distribution folder and zip.
.DESCRIPTION
  One-command, repeatable packaging. With no arguments it prepares libmpv,
  builds release, auto-detects the runtime DLL, cleans/stages dist/windows-x64,
  writes manifests, hashes and a versioned zip. The simplest entry point is
  scripts\package-windows.cmd (double-click or run from a terminal).
.PARAMETER OutputDir
  Staging directory. Defaults to dist/windows-x64.
.PARAMETER MpvLibraryDir
  Directory containing the runtime DLL (mpv-2.dll / libmpv-2.dll ...). Defaults
  to MPV_LIBRARY_DIR, then auto-detection via PATH / common mpv folders.
.PARAMETER SkipBuild
  Reuse target/release/crystal-player-app.exe (useful for smoke-testing the
  packaging script without a full release rebuild).
.PARAMETER NoZip
  Skip creating the compressed archive / SHA256SUMS.txt.
#>
param(
    [string] $OutputDir = "",
    [string] $MpvLibraryDir = $env:MPV_LIBRARY_DIR,
    [switch] $SkipBuild,
    [switch] $NoZip
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $root

function Find-MpvRuntime {
    param([string] $Hint = "")
    $dirs = @()
    if ($Hint) { $dirs += $Hint }
    if ($env:MPV_LIBRARY_DIR) { $dirs += $env:MPV_LIBRARY_DIR }
    if ($env:MPV_SOURCE) {
        $dirs += Join-Path $env:MPV_SOURCE "64"
        $dirs += $env:MPV_SOURCE
    }
    $dirs += ($env:PATH -split ";") | Where-Object {
        $_ -and (Test-Path -LiteralPath $_ -PathType Container)
    }
    $dirs += "C:\Program Files\mpv", "C:\mpv"
    if ($env:LOCALAPPDATA) { $dirs += Join-Path $env:LOCALAPPDATA "mpv" }
    $dirs += Join-Path $root "third_party\mpv"
    $names = @("mpv-2.dll", "libmpv-2.dll", "mpv-1.dll", "libmpv-1.dll")
    foreach ($dir in ($dirs | Select-Object -Unique)) {
        if (-not (Test-Path -LiteralPath $dir -PathType Container)) { continue }
        $dll = Get-ChildItem -LiteralPath $dir -File -ErrorAction SilentlyContinue |
            Where-Object { $names -contains $_.Name } |
            Select-Object -First 1
        if ($dll) { return $dll }
    }
    return $null
}

$cargo = Get-Content -LiteralPath (Join-Path $root "Cargo.toml") -Raw -Encoding utf8
$match = [regex]::Match($cargo, '(?ms)\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
$version = if ($match.Success) { $match.Groups[1].Value } else { "0.0.0" }
$commit = ""
try { $commit = (git -C $root rev-parse --short HEAD 2>$null).Trim() } catch {}
$builtAt = (Get-Date).ToUniversalTime().ToString("o")

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $root "dist\windows-x64"
}
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir).TrimEnd("\")
$rootFull = [System.IO.Path]::GetFullPath($root).TrimEnd("\")
$volumeRoot = [System.IO.Path]::GetPathRoot($OutputDir).TrimEnd("\")
if ($OutputDir -eq $rootFull -or $OutputDir -eq $volumeRoot -or $OutputDir.Length -le 3) {
    throw "refusing to clean unsafe OutputDir: $OutputDir"
}
$zipPath = Join-Path (Split-Path -Parent $OutputDir) ("player-$version-windows-x64.zip")
if (-not $NoZip -and (Test-Path -LiteralPath $zipPath)) {
    Remove-Item -LiteralPath $zipPath -Force
}
if (Test-Path -LiteralPath $OutputDir) {
    Remove-Item -LiteralPath $OutputDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

if (-not $SkipBuild) {
    . (Join-Path $PSScriptRoot "setup-mpv-windows.ps1")
    cargo build -p crystal-player-app --release --features mpv --locked
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$exe = Join-Path $root "target\release\crystal-player-app.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    throw "release executable not found: $exe (run without -SkipBuild first)"
}

Copy-Item -LiteralPath $exe -Destination (Join-Path $OutputDir "CrystalPlayer.exe") -Force

$resources = @(
    "resources/icons/app.ico",
    "resources/images/logo.png",
    "resources/images/thumb-video.png",
    "resources/images/thumb-audio.png",
    "resources/demo/sample.wav",
    "resources/demo/cover.png",
    "resources/audio/README.md"
)
foreach ($relative in $resources) {
    $source = Join-Path $root $relative
    if (-not (Test-Path -LiteralPath $source)) {
        Write-Warning "resource missing, skipped: $relative"
        continue
    }
    $destination = Join-Path $OutputDir $relative
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $destination) | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination -Force
}

$dll = Find-MpvRuntime -Hint $MpvLibraryDir
if (-not $dll) {
    throw "libmpv runtime DLL not found (mpv-2.dll / libmpv-2.dll). Put it in MPV_LIBRARY_DIR, PATH, third_party\mpv, or pass -MpvLibraryDir."
}
Copy-Item -LiteralPath $dll.FullName -Destination (Join-Path $OutputDir $dll.Name) -Force
Write-Host "Staged libmpv runtime: $($dll.Name) from $($dll.DirectoryName)" -ForegroundColor Green

$manifest = [ordered]@{
    name = "Crystal Player"
    version = $version
    channel = "windows-x64"
    commit = $commit
    built_at_utc = $builtAt
    has_libmpv = $true
}
$manifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDir "version.json") -Encoding utf8
$version | Set-Content -LiteralPath (Join-Path $OutputDir "VERSION.txt") -Encoding utf8

@"
Crystal Player $version (windows-x64)

Run CrystalPlayer.exe, optionally pass media files (drag files onto the window as well):
  CrystalPlayer.exe --open "F:\Media\clip.mp4" "F:\Music\song.flac"

Load Demo streams the hosted demo track: https://xephyrus.github.io/audio/Sia-Unstoppable.mp3
No demo MP3 is bundled; resources/audio/README.md explains the optional local copy.

libmpv is not owned by this project. Respect upstream libmpv/mpv licenses when
redistributing the runtime DLL included next to the executable.
"@ | Set-Content -LiteralPath (Join-Path $OutputDir "README.txt") -Encoding utf8

$hashFile = Join-Path $OutputDir "SHA256SUMS.txt"
if (-not $NoZip) {
    $lines = Get-ChildItem -LiteralPath $OutputDir -Recurse -File |
        Where-Object { $_.FullName -ne $hashFile } |
        Sort-Object FullName |
        ForEach-Object {
            $relative = [System.IO.Path]::GetRelativePath($OutputDir, $_.FullName).Replace('\', '/')
            $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            "$hash  $relative"
        }
    $lines | Set-Content -LiteralPath $hashFile -Encoding utf8
    Compress-Archive -Path (Join-Path $OutputDir "*") -DestinationPath $zipPath -CompressionLevel Optimal
    Write-Host "Created $zipPath" -ForegroundColor Green
} else {
    Write-Host "Skipped archive/hash creation (-NoZip)" -ForegroundColor Yellow
}

Write-Host "Staged Crystal Player $version -> $OutputDir" -ForegroundColor Green
