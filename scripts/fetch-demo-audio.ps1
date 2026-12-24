#Requires -Version 7
<#
.SYNOPSIS
  Downloads the Load Demo audio track into resources/audio/ (not committed).
.PARAMETER Url
  HTTPS URL of Sia-Unstoppable.mp3 (or any demo MP3).
.PARAMETER OutFile
  Destination path relative to the repo root.
#>
param(
    [Parameter(Mandatory = $true)]
    [string] $Url,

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
