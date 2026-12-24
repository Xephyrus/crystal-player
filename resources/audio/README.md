# Demo audio (not committed)

The in-app **Load Demo** action streams the hosted demo audio:

```text
https://xephyrus.github.io/audio/Sia-Unstoppable.mp3
```

This local folder is only for an optional offline copy / local scan fixture — it is **not** required by Load Demo. The MP3 is intentionally **not** stored in git (size / licensing). If you want a local copy, either:

1. Copy the file here as `Sia-Unstoppable.mp3`, or
2. Run from the repo root:

```powershell
pwsh -File .\scripts\fetch-demo-audio.ps1
```

The committed `resources/demo/sample.wav` remains a CI / offline fixture and is the fallback for local fixture scans and Open Files.
