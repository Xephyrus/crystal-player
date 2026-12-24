# Media Engine

Playback is owned by **libmpv**. FFmpeg is auxiliary (probe / covers), not a second player. Decision record: [ADR-001](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md). Agent rules: [AGENTS.md](../AGENTS.md) §6.

## Responsibilities

| Concern | Owner |
|---------|-------|
| Decode + A/V output + tracks/subs/speed | libmpv via `MpvEngine` |
| Engine port for app/UI | `MediaEngine` trait |
| Offline probe / video-frame covers | optional ffmpeg helpers in infrastructure; Windows Shell thumbnail fallback when ffmpeg is absent |
| Cover art / thumbnails | sidecar → lofty embedded picture → ffmpeg frame → Windows Shell BMP cache (`infrastructure::resolve_cover_path`) |
| Persistence of history / library / session queue | `infrastructure::SqliteMediaLibrary` + migrations (Phase 4 / 4.1 / 5.1); not an engine concern |
| URL / stream load | `MediaSource::Url` via mpv `loadfile` (http/https from UI); light Stream badge / host title (no HLS chrome) |

Do **not** introduce GStreamer or Symphonia as parallel playback engines.

## `MediaEngine` contract

Implemented in `crates/crystal-player-engine`:

- `load` / `play` / `pause` / `stop` / `seek`
- `begin_load` / `poll_load` / `has_pending_load` / `cancel_load` — non-blocking load lifecycle; default `begin_load` falls back to synchronous `load` for Mock/simple engines
- `set_volume` / `set_speed` / `set_muted`
- `get_position` / `get_duration` / `get_state` / volume/speed/mute getters
- `current_media` — owned `Option<MediaItem>` snapshot
- `poll` — mock finalizes `Ended`; mpv handle requests refresh + drains events
- `begin_set_video_target` / `poll_video_target` / `has_pending_video_target` / `set_video_target` / `video_size` / `has_video_track`

### MockEngine (default)

- Wall-clock position while `Playing` (scaled by playback speed)
- Uses a fixed 180-second virtual duration for loaded media (set on both the engine and `MediaItem.duration`); this is not the real file duration — the bundled demo WAV is about 0.25 s
- Used by CI and when the `mpv` feature is off

### MpvEngine (feature `mpv`)

- Binding: `libmpv2` with **default features disabled** (no render API in Phase 2)
- Init options: `vo=null`, `terminal=no`, `idle=yes`, `keep-open=yes`, `force-window=no`, `input-cursor=no`, `audio-display=no`, `cover-art-auto=no`, bounded `network-timeout` (audio-first; cover art never selects a video track)
- Worker thread owns `Mpv`; UI `MpvEngine` handle implements `MediaEngine` via command RPC + cached snapshot
- Direct `load` is synchronous for tests/direct callers (local files ~15 s, http(s) ~8 s with matching `network-timeout`); production `AppState` uses `begin_load` + `poll_load` so the UI thread never waits for `FileLoaded`. Failed loads restore the prior snapshot. On timeout, cancel, or shutdown the worker issues `stop` and exits the wait loop promptly; `cancel_load` sets the shared cancellation flag.
- `stop` is soft (pause + seek 0) so the file stays loaded (aligned with Mock)
- Play after `Ended` seeks to start then unpauses
- Natural EOF is detected through the observed `eof-reached` property: with `keep-open=yes` mpv pauses at the end and does not send `EndFile(eof)`
- `Stopped` and `Error` survive passive property/`Refresh` updates; only an explicit playback command or a new load resets them (rules live in `crystal-player-engine/src/state_machine.rs`)
- Position updates throttled (~100ms); event queue bounded (drop on overflow); `Refresh` coalesced
- `poll` requests refresh + drains events; `take_runtime_error` feeds `AppState.status_message`
- `create_default_engine()` falls back to Mock on init failure and may set a startup notice
- Demo audio: in-app `Load Demo` streams `DEMO_MEDIA_URL` (`https://xephyrus.github.io/audio/Sia-Unstoppable.mp3`) as a URL media item on the audio lane with the branded cover; `resolve_demo_media_path()` remains for local fixture scans / offline Open Files (optional local MP3, then committed WAV fallback)

Enable locally (Windows):

```powershell
. .\scripts\setup-mpv-windows.ps1
cargo run -p crystal-player-app --features mpv
```

### Windows libmpv 准备

- `libmpv2-sys` emits `cargo:rustc-link-lib=mpv`; MSVC needs both the runtime DLL (`libmpv-2.dll` / `mpv-2.dll`) visible to the loader and an MSVC import library (`mpv.lib`) on `LIB`.
- The shinchiro `mpv-dev` release archives contain the DLL, headers and `libmpv.dll.a` (MinGW), but no MSVC import library. Generate `mpv.lib` from the DLL exports (`dumpbin /exports libmpv-2.dll`, write a `.def` with `LIBRARY libmpv-2.dll` + the export names, then `lib /def:mpv.def /out:mpv.lib /machine:x64`) or use a dev package that ships one.
- Then dot-source `scripts/setup-mpv-windows.ps1` in the current PowerShell session — it adds the DLL folder to `PATH` and the import-library folder to `LIB`. Do not expect `pwsh -File ...` to keep those changes in the caller shell.

### Real mpv smoke test

With DLL + `mpv.lib` available and the `mpv` feature enabled, the opt-in integration tests drive the real backend. Run `pwsh -File .\scripts\check.ps1 -MpvSmoke` for the default gate plus headless application smoke; the real GPU UI embedding smoke is manual `pwsh -File .\scripts\check.ps1 -UiSmoke` (save work first — see warning below).

```powershell
. .\scripts\setup-mpv-windows.ps1
$env:CRYSTAL_MPV_SMOKE = '1'
cargo test -p crystal-player-application --features crystal-player-engine/mpv --test mpv_runtime_smoke -- --nocapture
cargo test -p crystal-player-ui --features crystal-player-engine/mpv --test video_runtime_smoke -- --nocapture
```

Application smoke generates a 4-second WAV/cover fixture and covers position advance, natural EOF → `Ended` (the `eof-reached` path), replay from `Ended`, `Stopped` persistence, queue auto-advance, sidecar-cover exclusion, and lavfi video-track detection. UI smoke creates a real `VideoHost` child HWND under a hidden/off-screen test parent and covers non-blocking video-target attach/poll, frame size, and detach. The old test used `GetDesktopWindow()` plus `ShowWindow` / `SetWindowPos(HWND_TOP)`, attaching a visible libmpv GPU surface directly to the desktop; that caused DWM thumbnail / taskbar composition anomalies (`预览无法开始`, taskbar window paints in PrintWindow but is not composited on screen; Explorer restart may not recover). The current test uses a private off-screen popup and is explicit `-UiSmoke` only, not part of `-MpvSmoke`. Recovery: `Win+Ctrl+Shift+B` graphics reset; if the taskbar is back but window ghosts / other DWM composition artifacts remain, `Win+L` lock then unlock (rebuilds DWM composition without closing apps); otherwise sign out / restart. The DeepSeek Harness black rectangle observed after the pre-fix incident disappeared after a full restart and is not asserted to be an independent DeepSeek/Chromium issue. Smoke runs have process-tree timeouts. Without `CRYSTAL_MPV_SMOKE=1` they are skipped; CI only runs the non-linking `--features crystal-player-app/mpv` clippy check.

## Threading model

```text
UI thread                    Media worker
─────────                    ────────────
MpvEngine handle
  commands (sync reply) ───► libmpv ops + wait_event
  CachedSnapshot      ◄───── property (incl. eof-reached) / end-file updates
  PlayerEvent (drain) ◄───── throttled position, state, …
```

Rules:

1. UI must not call libmpv FFI directly.
2. Prefer message passing; do not share the raw `Mpv` handle with the UI thread.
3. Throttle `PositionChanged` to avoid redraw storms.
4. On `Drop`, send `Quit` and join the worker.
5. Windows video surfaces use the HWND `wid` embedding path validated in ADR-002; cross-platform / Render API paths remain out of scope.
6. Media loads and video target updates expose non-blocking `begin_*` / `poll_*` methods; `AppState` drives pending work from `playback_snapshot` and the UI pump. Timeout and shutdown use `stop` / `cancel_load` to abort the worker's in-flight wait.

## Playback state

Use `PlaybackState` (`Idle`, `Loading`, `Playing`, `Paused`, `Buffering`, `Seeking`, `Stopped`, `Ended`, `Error`). Prefer this enum over scattered booleans.

`Ended` is derived from the `eof-reached` flag (or `EndFile(eof)` if delivered). `Stopped` and `Error` are preserved across passive pause/refresh events; they only clear on explicit commands or a new load.

## Events

`PlayerEvent` covers load, state, position, duration, volume, speed, mute, video size, finished, and errors. In the current `MpvEngine` the worker updates `CachedSnapshot` and emits `PlayerEvent`s; the handle drains them and `AppState` reads the cached snapshot through `MediaEngine` getters. `take_runtime_error` exposes the last async error to `AppState.status_message`.

Library scanning, playback history and resume positions are handled outside the engine: the application opens the media source, then optionally seeds the position from `MediaLibrary::resume_position`; saving happens in `AppState`. See [ARCHITECTURE.md](ARCHITECTURE.md) and [ADR-003](decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md).

## Video rendering (Phase 5.2)

GPUI has its own GPU pipeline. A plain image widget is **not** used for video. [ADR-002](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md) selects **Windows HWND child embedding** via libmpv `wid`.

Runtime shape:

1. `MpvEngine` still starts with `vo=null`.
2. UI creates a child HWND over the Player artwork region and sends `PlaybackCommand::SetVideoTarget`.
3. Worker sets `wid` + `vo=gpu` (idempotent on the same handle); observes `vid` / `dwidth`/`dheight` → track flag + `VideoSizeChanged`. Attach is gated on `has_video_track` (`vid > 0`), not only frame size, so `vo=null` cannot chicken-egg the embed. mpv starts with `audio-display=no` / `cover-art-auto=no` and excludes album-art tracks, so embedded/sidecar cover art never triggers video embedding. Target updates are non-blocking (`begin_set_video_target` / `poll_video_target`); the UI polls results through `playback_snapshot` and its pump rather than waiting on `render`.
4. Audio-only media keeps cover art, detaches and destroys the host. Leaving Player while a video is active only hides the host and keeps the target bound, so returning shows the same surface without re-init.
5. Detach before HWND destroy (`AppShell::drop` / `AppState::drop` / worker `Quit`). Child uses `SetWindowPos(HWND_TOP)` after show so it stays above the D3D layer.

Checklist status:

1. GPUI window opens — yes
2. libmpv loads a local MP4 — yes (`Open Files`, Windows + `mpv`)
3. Video displays; audio plays — yes (HWND host)
4. Resize / pause / resume / seek — yes (bounds sync + existing controls)
5. Windows validated; macOS/Linux — **not yet**
6. Resources released on window close — yes (detach then destroy)

Generate a tiny fixture with `pwsh -File .\scripts\gen-demo-video.ps1` (needs ffmpeg) or open any local MP4.

## Format compatibility

Never decide playability by extension alone. Prefer engine/probe metadata for container, codecs, tracks, and hardware capability. Unsupported media must yield a clear error to the user.
