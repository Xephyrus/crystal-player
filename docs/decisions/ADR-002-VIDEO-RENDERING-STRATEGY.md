# ADR-002: Video Rendering Strategy

## Status

Accepted (interim) — audio-first remains in effect through Phase 3.3; the planned video-embedding spike has not started and is carried beyond Phase 3.

## Context

Crystal Player uses GPUI for the desktop UI and libmpv for playback ([ADR-001](ADR-001-MEDIA-ENGINE-SELECTION.md)). GPUI owns its GPU/compositor pipeline. libmpv can output video through its own VO backends or the Render API. Combining them incorrectly yields blank surfaces, tearing, or lifetime bugs.

Phase 2 goals prioritize a reliable **audio** path and a threaded `MediaEngine` boundary before locking a video strategy.

## Decision

1. **Phase 2 and the completed Phase 3.1–3.3 ship audio-first**: initialize libmpv with `vo=null` (and related embedding-friendly options). Video pixels are not presented in the GPUI window yet.
2. **Do not claim a video strategy is validated** until a documented spike proves: local MP4 loads, frames appear, audio plays, pause/seek/resize work, and resources release on window close (Windows first).
3. **Candidate approaches for the video-embedding spike** (still open after Phase 3; to evaluate, not pre-commit):
   - libmpv **Render API** (OpenGL/software) feeding a GPUI-compatible texture/surface
   - Platform **HWND / child window** VO hosted beside or under the GPUI view (Windows-first)
   - Temporary external VO only for debugging (not a product path)

## Consequences

### Positive

- Unblocks real decode/playback and worker/command plumbing without blocking on GPU interop.
- Keeps CI green without requiring GPU VO validation in Phase 2.
- Forces a clear ADR update once the spike completes.

### Negative / risks

- The Player page has real cover artwork since Phase 3.3, but still has no video surface.
- Some video-only edge cases cannot be tested end-to-end yet.

## Impact on architecture

- `MpvEngine` lives in `crystal-player-engine` behind the `mpv` feature; the worker owns the `libmpv2::Mpv` handle.
- UI continues to consume `PlaybackSnapshot` only.
- When video lands, expect a dedicated render adapter module and an update to this ADR (status → superseded or expanded with the chosen path).
- Status check after Phase 3.3: `MpvEngine` still sets `vo=null`, no GPUI render adapter exists, and video playback must not be advertised as supported.

## Related

- [docs/MEDIA_ENGINE.md](../MEDIA_ENGINE.md)
- [ADR-001-MEDIA-ENGINE-SELECTION.md](ADR-001-MEDIA-ENGINE-SELECTION.md)
