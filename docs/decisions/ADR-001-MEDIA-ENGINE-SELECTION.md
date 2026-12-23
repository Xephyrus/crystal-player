# ADR-001: Media Engine Selection

## Status

Accepted

## Context

Crystal Player needs broad format compatibility for local audio and video, including containers, codecs, subtitles, audio tracks, speed control, and hardware decoding where available. The UI is GPUI; decoding must not live inside the UI layer.

## Problem

Which media stack should own playback for a long-lived desktop player built in Rust?

## Options considered

### A. libmpv (selected)

- Excellent format coverage via mpv's FFmpeg-backed pipeline
- Playback controls, tracks, subtitles, and hardware decode are mature
- Requires FFI and careful video-output integration with GPUI

### B. GStreamer

- Powerful pipelines and rich processing graph
- Heavier plugin/deployment story and steeper integration cost for a classic player UI

### C. Symphonia + custom video stack

- Strong pure-Rust audio story
- Video decode, A/V sync, buffering, and output would need substantial custom work
- Format support becomes an ongoing maintenance burden

## Decision

Use **libmpv as the primary playback engine**. Use **FFmpeg separately only where needed** for probing, cover art, and similar offline media tasks — not as a second playback engine.

All application code depends on the `MediaEngine` trait in `crystal-player-engine`. Concrete backends:

- `MockEngine` — Phase 1 development and tests
- `MpvEngine` — Phase 2+ production backend

## Consequences

### Positive

- Format compatibility without reinventing a decoder stack
- Clear separation: GPUI never owns decoding
- Backend can be swapped without rewriting domain/application logic

### Negative / risks

- FFI and dynamic library packaging on Windows/macOS/Linux
- GPUI + libmpv video rendering still needs its technical spike (see [ADR-002](ADR-002-VIDEO-RENDERING-STRATEGY.md); not started as of Phase 3.3)
- Must not introduce GStreamer/Symphonia as parallel playback engines

## Impact on architecture

- `crystal-player-engine` owns traits, events, and backends
- `crystal-player-application` talks to engines via commands/events
- `crystal-player-ui` consumes snapshots/state only
- Detailed engine rules live in [docs/MEDIA_ENGINE.md](../MEDIA_ENGINE.md)
