#Requires -Version 7
<#
.SYNOPSIS
  Builds and stages a Windows x64 Crystal Player distribution folder and zip.
.DESCRIPTION
  Run from anywhere in pwsh. Requires the libmpv DLL/import library when
  -SkipBuild is not set (see scripts/setup-mpv-windows.ps1). The output folder
  defaults to dist/windows-x64 (ignored by git) and never commits binaries.
.PARAMETER OutputDir
  Staging directory. Defaults to dist/windows-x64.
.PARAMETER MpvLibraryDir
  Directory containing the runtime DLL (mpv-2.dll / libmpv-2.dll ...). Defaults
  to MPV_LIBRARY_DIR; a warning is emitted when no DLL is supplied.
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

if (-not $SkipBuild) {
    . (Join-Path $PSScriptRoot "setup-mpv-windows.ps1")
    cargo build -p crystal-player-app --release --features mpv
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$exe = Join-Path $root "target\release\crystal-player-app.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    throw "release executable not found: $exe (run without -SkipBuild first)"
}

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $root "dist\windows-x64"
}
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $OutputDir "CrystalPlayer.exe") -Force

$resources = @(
    "resources/icons/app.ico",
    "resources/images/logo.png",
    "resources/images/sound.png",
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

$dllNames = @("mpv-2.dll", "libmpv-2.dll", "mpv-1.dll", "libmpv-1.dll")
if ($MpvLibraryDir -and (Test-Path -LiteralPath $MpvLibraryDir)) {
    $dll = Get-ChildItem -LiteralPath $MpvLibraryDir -File -ErrorAction SilentlyContinue |
        Where-Object { $dllNames -contains $_.Name } |
        Select-Object -First 1
    if ($dll) {
        Copy-Item -LiteralPath $dll.FullName -Destination (Join-Path $OutputDir $dll.Name) -Force
        Write-Host "Staged libmpv runtime: $($dll.Name)" -ForegroundColor Green
    } else {
        Write-Warning "no libmpv runtime DLL found in $MpvLibraryDir; package will start with the Mock engine fallback"
    }
} else {
    Write-Warning "no libmpv DLL staged; pass -MpvLibraryDir or set MPV_LIBRARY_DIR to include real playback"
}

$cargo = Get-Content -LiteralPath (Join-Path $root "Cargo.toml") -Raw -Encoding utf8
$match = [regex]::Match($cargo, '(?ms)\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
$version = if ($match.Success) { $match.Groups[1].Value } else { "0.0.0" }
$commit = ""
try { $commit = (git -C $root rev-parse --short HEAD 2>$null).Trim() } catch {}
$builtAt = (Get-Date).ToUniversalTime().ToString("o")

$manifest = [ordered]@{
    name = "Crystal Player"
    version = $version
    channel = "windows-x64"
    commit = $commit
    built_at_utc = $builtAt
    has_libmpv = [bool]($dll)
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
    $zipPath = Join-Path (Split-Path -Parent $OutputDir) ("CrystalPlayer-$version-windows-x64.zip")
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    Compress-Archive -Path (Join-Path $OutputDir "*") -DestinationPath $zipPath -CompressionLevel Optimal
    Write-Host "Created $zipPath" -ForegroundColor Green
} else {
    Write-Host "Skipped archive/hash creation (-NoZip)" -ForegroundColor Yellow
}

Write-Host "Staged Crystal Player $version -> $OutputDir" -ForegroundColor Green
