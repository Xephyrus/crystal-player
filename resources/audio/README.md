# Demo audio (not committed)

Place `Sia-Unstoppable.mp3` in this folder for the in-app **Load Demo** action.

The MP3 is intentionally **not** stored in git (size / licensing). Host it on your own CDN or local share, then either:

1. Copy the file here as `Sia-Unstoppable.mp3`, or
2. Run from the repo root:

```powershell
pwsh -File .\scripts\fetch-demo-audio.ps1 -Url "https://your-host/Sia-Unstoppable.mp3"
```

If this file is missing, Crystal Player falls back to `resources/demo/sample.wav` (CI / offline).
