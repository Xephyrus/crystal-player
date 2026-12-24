# ADR-002: Video Rendering Strategy

## Status

Accepted — Phase 5.2 chooses **Windows HWND child-window embedding** via libmpv `wid`. macOS/Linux and a Render API path remain future work.

## Context

Crystal Player uses GPUI for the desktop UI and libmpv for playback ([ADR-001](ADR-001-MEDIA-ENGINE-SELECTION.md)). GPUI owns its GPU/compositor pipeline (D3D11 on Windows). libmpv can output video through VO backends or the Render API. Combining them incorrectly yields blank surfaces, tearing, or lifetime bugs.

Through Phase 5.1 the product shipped **audio-first** with `vo=null`. Phase 5.2 adds a Windows video closed loop without claiming cross-platform embedding.

## Decision

1. **Default init stays `vo=null`** until a video target is attached, so CI / headless / Mock paths never require a GPU VO.
2. **Chosen product path (Windows):** the UI owns a Win32 **child HWND** over the Player artwork region; `AppShell` reports layout bounds; `MediaEngine::set_video_target` passes that HWND to libmpv as `wid` and switches `vo` to `gpu`. Target updates from the shell are queued with `begin_set_video_target` and polled via `poll_video_target` / `is_refreshing` instead of blocking render. Leaving Player while a video is active hides the host but keeps the target bound; audio-only media detaches and destroys it. Attach failures hide the host and fall back to GPUI cover art.
3. **Rejected for Phase 5.2:**
   - libmpv **Render API** → GPUI texture (no stable foreign-texture hook in-repo; GL/D3D interop fights GPUI’s compositor).
   - External top-level VO window (debug-only, not embeddable in the shell).
4. **Threading:** create / move / destroy the child HWND on the **UI thread**; set `wid` / `vo` only on the **mpv worker** thread. Detach (`vo=null`, `wid=0`) before destroying the HWND (`AppShell::drop` and `AppState::drop`).
5. **Scope limits:** Windows + `--features mpv` only; no subtitles / multi-audio / FFmpeg frame covers in 5.2.

## Consequences

### Positive

- Frames appear inside the Player page without rewriting GPUI’s renderer.
- Audio path and CI stay unchanged when no target is attached.
- `vid` / `PlayerEvent::VideoSizeChanged` / `PlaybackSnapshot::has_video()` drive host visibility (`has_video_track` breaks the `dwidth`↔attach chicken-egg under `vo=null`).
- Cover-art tracks are excluded: mpv starts with `audio-display=no` / `cover-art-auto=no`, and album-art tracks are not treated as video; GPUI keeps rendering cover art for audio.

### Negative / risks

- Child HWND z-order, rounding, and theming will not perfectly match GPUI chrome (accepted for 5.2).
- Resize / DPI / sidebar / fullscreen rely on layout bounds callbacks; missed bounds leave the last rect until the next paint. The host is moved/hidden via Win32; `set_bounds` errors are logged rather than retried automatically.
- macOS/Linux still have no embed path.

## Impact on architecture

- `VideoTarget` in `crystal-player-engine` (window handle only); `PlaybackCommand::SetVideoTarget` for synchronous/drop paths, `begin_set_video_target` / `poll_video_target` for shell-driven async updates.
- UI module `crystal-player-ui::platform::video_host` (Windows) + stub elsewhere.
- Library folder scans include recognized video extensions (title = stem, cover resolution; duration remains unknown until playback); Open Files only skips clearly non-media extensions and lets the engine validate everything else (including uncommon video containers).

## Related

- [docs/MEDIA_ENGINE.md](../MEDIA_ENGINE.md)
- [ADR-001-MEDIA-ENGINE-SELECTION.md](ADR-001-MEDIA-ENGINE-SELECTION.md)
