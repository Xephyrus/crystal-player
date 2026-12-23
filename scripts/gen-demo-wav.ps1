# Generate a tiny silent WAV used by Load Demo.
# Prefer PowerShell 7: pwsh -File .\scripts\gen-demo-wav.ps1

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$dir = Join-Path $root 'resources\demo'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$path = Join-Path $dir 'sample.wav'

$sampleRate = 8000
$channels = 1
$bitsPerSample = 8
$durationSec = 0.25
$numSamples = [int]($sampleRate * $durationSec)
$dataSize = $numSamples * $channels * ($bitsPerSample / 8)
$byteRate = $sampleRate * $channels * ($bitsPerSample / 8)
$blockAlign = $channels * ($bitsPerSample / 8)

$ms = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter $ms
try {
    $bw.Write([Text.Encoding]::ASCII.GetBytes('RIFF'))
    $bw.Write([int](36 + $dataSize))
    $bw.Write([Text.Encoding]::ASCII.GetBytes('WAVE'))
    $bw.Write([Text.Encoding]::ASCII.GetBytes('fmt '))
    $bw.Write([int]16)
    $bw.Write([int16]1)
    $bw.Write([int16]$channels)
    $bw.Write([int]$sampleRate)
    $bw.Write([int]$byteRate)
    $bw.Write([int16]$blockAlign)
    $bw.Write([int16]$bitsPerSample)
    $bw.Write([Text.Encoding]::ASCII.GetBytes('data'))
    $bw.Write([int]$dataSize)
    for ($i = 0; $i -lt $numSamples; $i++) {
        $bw.Write([byte]128)
    }
    $bw.Flush()
    [IO.File]::WriteAllBytes($path, $ms.ToArray())
}
finally {
    $bw.Dispose()
    $ms.Dispose()
}

Write-Host "Wrote $path ($((Get-Item $path).Length) bytes)"
