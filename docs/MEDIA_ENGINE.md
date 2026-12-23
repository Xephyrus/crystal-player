# Media Engine

Playback is owned by **libmpv**. FFmpeg is auxiliary (probe / covers), not a second player. Decision record: [ADR-001](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md). Agent rules: [AGENTS.md](../AGENTS.md) §6.

## Responsibilities

| Concern | Owner |
|---------|-------|
| Decode + A/V output + tracks/subs/speed | libmpv via `MpvEngine` |
| Engine port for app/UI | `MediaEngine` trait |
| Offline probe / cover extract | FFmpeg helpers in infrastructure (later) |
| Persistence of history / library | SQLite (later) |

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
- Default demo duration aligned on engine duration and `MediaItem.duration`
- Used by CI and when the `mpv` feature is off

### MpvEngine (feature `mpv`)

- Binding: `libmpv2` with **default features disabled** (no render API in Phase 2)
- Init options: `vo=null`, `terminal=no`, `idle=yes`, `keep-open=yes` (audio-first)
- Worker thread owns `Mpv`; UI `MpvEngine` handle implements `MediaEngine` via command RPC + cached snapshot
- `load` waits for `FileLoaded` (timeout) before returning; failed loads restore the prior snapshot
- `stop` is soft (pause + seek 0) so the file stays loaded (aligned with Mock)
- Play after `Ended` seeks to start then unpauses
- Position updates throttled (~100ms); event queue bounded (drop on overflow); `Refresh` coalesced
- `poll` requests refresh + drains events; `take_runtime_error` feeds `AppState.status_message`
- `create_default_engine()` falls back to Mock on init failure and may set a startup notice
- Demo path: `resolve_demo_media_path()` → `resources/demo/sample.wav`

Enable locally (Windows): `pwsh -File .\scripts\setup-mpv-windows.ps1` then  
`cargo run -p crystal-player-app --features mpv`.

## Threading model

```text
UI thread                    Media worker
─────────                    ────────────
MpvEngine handle
  commands (sync reply) ───► libmpv ops + wait_event
  CachedSnapshot      ◄───── property / end-file updates
  PlayerEvent (drain) ◄───── throttled position, state, …
```

Rules:

1. UI must not call libmpv FFI directly.
2. Prefer message passing; do not share the raw `Mpv` handle with the UI thread.
3. Throttle `PositionChanged` to avoid redraw storms.
4. On `Drop`, send `Quit` and join the worker.
5. Video surfaces remain out of scope until the ADR-002 Phase 3 spike.

## Playback state

Use `PlaybackState` (`Idle`, `Loading`, `Playing`, `Paused`, `Buffering`, `Seeking`, `Stopped`, `Ended`, `Error`). Prefer this enum over scattered booleans.

## Events

`PlayerEvent` covers load, state, position, duration, volume, speed, mute, video size, finished, and errors. Application code maps events into `AppState` / snapshots for GPUI.

## Video rendering risk

GPUI has its own GPU pipeline. libmpv Render API / platform surfaces need an explicit adapter — a plain image widget is **not** assumed sufficient for high-performance video.

Phase 2 decision: see [ADR-002](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md) — audio-only for now.

Required before locking a product video strategy (Phase 3 spike):

1. GPUI window opens
2. libmpv loads a local MP4
3. Video displays; audio plays
4. Resize / pause / resume / seek behave
5. Windows (then macOS/Linux) paths validated
6. Resources released on window close

## Format compatibility

Never decide playability by extension alone. Prefer engine/probe metadata for container, codecs, tracks, and hardware capability. Unsupported media must yield a clear error to the user.
