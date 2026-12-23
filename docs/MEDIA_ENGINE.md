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
- `current_media` — currently loaded `MediaItem`, if any
- `poll` — optional bookkeeping before reading state (mock uses this to finalize `Ended`)

Phase 1.x ships `MockEngine` for UI development and unit tests:

- Wall-clock position while `Playing` (scaled by playback speed)
- Default demo duration aligned on both engine duration and `MediaItem.duration`
- Deterministic enough for AppState / engine unit tests

`MpvEngine` arrives in Phase 2.

## Threading model (target)

```text
UI thread          Media worker
─────────          ────────────
commands  ───────► MediaEngine ops
                   (libmpv)
events    ◄─────── PlayerEvent (+ throttled position)
```

Rules:

1. UI must not block on media load/decode.
2. Prefer message passing over shared mutable engine state.
3. Do not share raw FFI pointers across threads without a proven ownership model.
4. Throttle `PositionChanged` to avoid full-tree redraw storms.
5. On shutdown, tear down engine, GPU surfaces, and worker tasks orderly.

Phase 1 intentionally runs `MockEngine` on the UI thread. Real mpv work must move to a worker before production use.

## Playback state

Use `PlaybackState` (`Idle`, `Loading`, `Playing`, `Paused`, `Buffering`, `Seeking`, `Stopped`, `Ended`, `Error`). Prefer this enum over scattered booleans.

## Events

`PlayerEvent` covers load, state, position, duration, volume, speed, mute, video size, finished, and errors. Application code maps events into `AppState` / snapshots for GPUI.

## Video rendering risk

GPUI has its own GPU pipeline. libmpv Render API / platform surfaces need an explicit adapter — a plain image widget is **not** assumed sufficient for high-performance video.

Required before locking a strategy (future **ADR-002**):

1. GPUI window opens
2. libmpv loads a local MP4
3. Video displays; audio plays
4. Resize / pause / resume / seek behave
5. Windows (then macOS/Linux) paths validated
6. Resources released on window close

## Format compatibility

Never decide playability by extension alone. Prefer engine/probe metadata for container, codecs, tracks, and hardware capability. Unsupported media must yield a clear error to the user.
