# Media Engine

Playback is owned by **libmpv**. FFmpeg is auxiliary (probe / covers), not a second player. Decision record: [ADR-001](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md). Agent rules: [AGENTS.md](../AGENTS.md) §6.

## Responsibilities

| Concern | Owner |
|---------|-------|
| Decode + A/V output + tracks/subs/speed | libmpv via `MpvEngine` |
| Engine port for app/UI | `MediaEngine` trait |
| Offline probe / video-frame covers | FFmpeg helpers in infrastructure (later) |
| Cover art | sidecar lookup + lofty embedded-picture extraction/cache (`infrastructure::resolve_cover_path`, Phase 3.3) |
| Persistence of history / library / session queue | `infrastructure::SqliteMediaLibrary` + migrations (Phase 4 / 4.1 / 5.1); not an engine concern |
| URL / stream load | `MediaSource::Url` via mpv `loadfile` (http/https from UI); light Stream badge / host title (no HLS chrome) |

Do **not** introduce GStreamer or Symphonia as parallel playback engines.

## `MediaEngine` contract

Implemented in `crates/crystal-player-engine`:

- `load` / `play` / `pause` / `stop` / `seek`
- `set_volume` / `set_speed` / `set_muted`
- `get_position` / `get_duration` / `get_state` / volume/speed/mute getters
- `current_media` — owned `Option<MediaItem>` snapshot
- `poll` — mock finalizes `Ended`; mpv handle requests refresh + drains events

### MockEngine (default)

- Wall-clock position while `Playing` (scaled by playback speed)
- Uses a fixed 180-second virtual duration for loaded media (set on both the engine and `MediaItem.duration`); this is not the real file duration — the bundled demo WAV is about 0.25 s
- Used by CI and when the `mpv` feature is off

### MpvEngine (feature `mpv`)

- Binding: `libmpv2` with **default features disabled** (no render API in Phase 2)
- Init options: `vo=null`, `terminal=no`, `idle=yes`, `keep-open=yes` (audio-first)
- Worker thread owns `Mpv`; UI `MpvEngine` handle implements `MediaEngine` via command RPC + cached snapshot
- `load` waits only for `FileLoaded` before returning (local files ~15 s, http(s) ~8 s with matching `network-timeout`); failed loads restore the prior snapshot. On timeout the worker issues `stop` and drains events so a hung load does not keep running after `LoadFailed` returns.
- `stop` is soft (pause + seek 0) so the file stays loaded (aligned with Mock)
- Play after `Ended` seeks to start then unpauses
- Natural EOF is detected through the observed `eof-reached` property: with `keep-open=yes` mpv pauses at the end and does not send `EndFile(eof)`
- `Stopped` and `Error` survive passive property/`Refresh` updates; only an explicit playback command or a new load resets them (rules live in `crystal-player-engine/src/state_machine.rs`)
- Position updates throttled (~100ms); event queue bounded (drop on overflow); `Refresh` coalesced
- `poll` requests refresh + drains events; `take_runtime_error` feeds `AppState.status_message`
- `create_default_engine()` falls back to Mock on init failure and may set a startup notice
- Demo path: `resolve_demo_media_path()` → `resources/demo/sample.wav`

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

With DLL + `mpv.lib` available and the `mpv` feature enabled, the opt-in integration test drives the real backend:

```powershell
. .\scripts\setup-mpv-windows.ps1
$env:CRYSTAL_MPV_SMOKE = '1'
cargo test -p crystal-player-application --features crystal-player-engine/mpv --test mpv_runtime_smoke -- --nocapture
```

It generates a 4-second WAV and covers position advance, natural EOF → `Ended` (the `eof-reached` path), replay from `Ended`, `Stopped` persistence, and queue auto-advance. Without `CRYSTAL_MPV_SMOKE=1` it is skipped; CI only runs the non-linking `--features crystal-player-app/mpv` clippy check.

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
5. Video surfaces remain out of scope until the ADR-002 video spike is completed (still open after Phase 3.3).

## Playback state

Use `PlaybackState` (`Idle`, `Loading`, `Playing`, `Paused`, `Buffering`, `Seeking`, `Stopped`, `Ended`, `Error`). Prefer this enum over scattered booleans.

`Ended` is derived from the `eof-reached` flag (or `EndFile(eof)` if delivered). `Stopped` and `Error` are preserved across passive pause/refresh events; they only clear on explicit commands or a new load.

## Events

`PlayerEvent` covers load, state, position, duration, volume, speed, mute, video size, finished, and errors. In the current `MpvEngine` the worker updates `CachedSnapshot` and emits `PlayerEvent`s; the handle drains them and `AppState` reads the cached snapshot through `MediaEngine` getters. `take_runtime_error` exposes the last async error to `AppState.status_message`.

Library scanning, playback history and resume positions are handled outside the engine: the application opens the media source, then optionally seeds the position from `MediaLibrary::resume_position`; saving happens in `AppState`. See [ARCHITECTURE.md](ARCHITECTURE.md) and [ADR-003](decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md).

## Video rendering risk

GPUI has its own GPU pipeline. libmpv Render API / platform surfaces need an explicit adapter — a plain image widget is **not** assumed sufficient for high-performance video.

Current status (after Phase 3.3): still audio-first; `MpvEngine` sets `vo=null`, no GPUI video render adapter exists, and video embedding remains unimplemented. [ADR-002](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md) is still an interim decision.

Open spike checklist (not yet done):

1. GPUI window opens
2. libmpv loads a local MP4
3. Video displays; audio plays
4. Resize / pause / resume / seek behave
5. Windows (then macOS/Linux) paths validated
6. Resources released on window close

## Format compatibility

Never decide playability by extension alone. Prefer engine/probe metadata for container, codecs, tracks, and hardware capability. Unsupported media must yield a clear error to the user.
