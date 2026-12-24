#Requires -Version 7
<#
.SYNOPSIS
  Downloads an optional local copy of the demo audio into resources/audio/ (not committed).
  The in-app Load Demo action streams the hosted URL directly and does not require this file.
.PARAMETER Url
  HTTPS URL of Sia-Unstoppable.mp3 (defaults to the canonical hosted demo URL).
.PARAMETER OutFile
  Destination path relative to the repo root.
#>
param(
    [string] $Url = "https://xephyrus.github.io/audio/Sia-Unstoppable.mp3",

    [string] $OutFile = "resources/audio/Sia-Unstoppable.mp3"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root $OutFile
$dir = Split-Path -Parent $dest
New-Item -ItemType Directory -Force -Path $dir | Out-Null

Write-Host "Downloading $Url -> $dest"
Invoke-WebRequest -Uri $Url -OutFile $dest -UseBasicParsing
Write-Host ("OK ({0:N1} MiB)" -f ((Get-Item $dest).Length / 1MB))
