# Generates a tiny local MP4 for manual Phase 5.2 video checks (not committed).
# Requires ffmpeg on PATH. Output: resources/demo/sample.mp4

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $root 'resources\demo'
$outFile = Join-Path $outDir 'sample.mp4'

New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
if (-not $ffmpeg) {
    Write-Error 'ffmpeg not found on PATH. Install ffmpeg or point Open Files at any local MP4.'
}

& ffmpeg -y -f lavfi -i 'testsrc=size=320x240:rate=15' -f lavfi -i 'sine=frequency=440:sample_rate=44100' `
    -t 3 -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest $outFile

Write-Host "Wrote $outFile"
Write-Host 'Open it via Library / Playlist → Open Files (Windows build with --features mpv).'
