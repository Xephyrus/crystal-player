# UI Guidelines

GPUI is the only desktop UI framework. Theme and layout tokens must stay centralized under `crates/crystal-player-ui/src/theme/`. Full agent rules: [AGENTS.md](../AGENTS.md) §5.

## Shell layout

```text
┌────────────────────────────────────────────────┐
│ Brand / current section                        │
├────────────┬───────────────────────────────────┤
│ Sidebar    │ Main view / Player artwork        │
│ Home       │                                   │
│ Player     │                                   │
│ Library    │                                   │
│ ...        │                                   │
├────────────┴───────────────────────────────────┤
│ position ████████░░░░ duration                 │
│ title · state · errors                         │
│ Load Demo / ±10s / Stop / Play · Mute · volume │
└────────────────────────────────────────────────┘
```

Pages: Home, Player, Library, Playlist, History, Favorites, Settings — each under `views/<name>/` (or a single module per page while thin).

Phase 3.1–3.3 control bar: progress/volume tracks, stop/mute/seek/prev/next, speed cycle button, and `status_message` for failures. Action buttons get explicit stable IDs from the caller (`control_button(id, label, …)`) so Play/Pause, Mute/Unmute and speed label changes never change element identity or collide with sibling buttons. When `PlaybackSnapshot::is_load_pending` is true, the state reads `Loading…` and a `Cancel Load` button (`ctrl-cancel-load`, `PlaybackCommand::CancelLoad`) appears before Load Demo; canceling returns to the prior playback state with `Load canceled.`. Progress/volume tracks support mouse-down and drag scrub (Phase 5.1; seek throttled). Player shows cover art via GPUI `img` when `MediaItem.thumbnail` is set; Playlist shows the session-restored in-memory queue. Global shortcuts on `AppShell`: `Space` / arrows / `M` / `S` / `N` / `P` / `F` (fullscreen) / `[` `]` (speed).

Library (Phase 4 / 5.1) shows the SQLite-backed local catalog with `Open Files` / `Scan Music Folder` / `Scan Demo` / `Choose Folder`, plus a stream URL row (`Paste URL` / `Play Stream`; the URL area is a static paste preview, not an editable text input). Scan status text includes imported/unchanged/skipped/pruned counts (incomplete walks note that prune was skipped). Rows split into a clickable play area (`library-play-{id}`) plus a sibling ☆/★ favorite toggle (`library-favorite-{id}`). Folder scan buttons disable while scanning; `Choose Folder` is blocked during a scan and drive roots are refused. `Open Files` uses a multi-file picker; Playlist also exposes Open Files. Progress and volume tracks support click and drag scrub; if mouse-up is missed the drag ends at the last held-pointer position (never a later hover position). Covers are cached per path (including misses) for the app session. Player shows a Stream badge and raw URL for http(s) sources. History shows recent progress rows (`history-{id}`) with a Stream marker for URL keys, refreshed asynchronously after progress saves; Favorites filters by `LibraryEntryView.is_favorite`. Messages live in `PlaybackSnapshot.library_message`.

## Design tokens

Colors (dark default):

| Token | Hex |
|-------|-----|
| BG_PRIMARY | `#111318` |
| BG_SECONDARY | `#191D24` |
| BG_TERTIARY | `#222833` |
| BG_CARD | `#1C2129` |
| TEXT_PRIMARY | `#F4F5F7` |
| TEXT_SECONDARY | `#A1A8B3` |
| TEXT_MUTED | `#6F7784` |
| ACCENT | `#4F8CFF` |
| BORDER | `#303743` |
| SUCCESS | `#35B779` |
| ERROR | `#F05D62` |

Spacing is a **4px grid** (`SPACE_1` … `SPACE_10`). Radii: SM 6 / MD 8 / LG 12 / XL 16.

Do not scatter hard-coded colors or spacing in views; map tokens through `Theme` helpers to GPUI types.

Known debt: a few controls still use raw pixel literals (e.g. `px(10.0)`, `size_px(44.0)`, `size_px(280.0)`); moving them into named size/spacing tokens is follow-up work.

## Components

```text
crystal-player-ui/src/
├── theme/
├── shell/
├── views/
└── components/
    ├── navigation/
    ├── player/
    ├── media/
    └── common/
```

Component names: `IconButton`, `PlaybackControls`, `MediaCard` — never `MyButton` / `ButtonNew`.

Interaction states to cover: default, hover, active, focused, disabled, loading (when async). Empty lists need empty states; icon buttons need tooltips.

Control-bar text buttons now expose hover tooltips (shortcut hints) and an active press opacity; focused ring styling is still minimal and should be filled in to match the states above.

## State

- Shared playback/navigation: `AppState` in application layer (`Box<dyn MediaEngine>` + optional status message).
- UI reads `PlaybackSnapshot`; it does not own a parallel play/pause boolean.
- `AppShell` runs a ~250 ms timer pump while the snapshot is `is_playing() || is_scanning || is_refreshing`. Each tick calls `playback_snapshot()` and `cx.notify()`, including the final tick that leaves that active set, so progress, `Ended`/`Paused`, scan completion and dirty-triggered library/history cache refreshes repaint. The pump stops itself once none of the conditions hold.
- Page-local UI only in the view.
- No libmpv / SQLite access from components.

## Known limitations (current)

- Letter shortcuts are global with no text-input context isolation yet (settings/search inputs will need to be excluded).
- Windows video surface (Phase 5.2): Player artwork region hosts a child HWND when `PlaybackSnapshot::has_video()`; otherwise cover art. See ADR-002.
- Cover resolution runs on the GPUI background executor for the current track (and on the scan/upsert background lanes for library work); results are cached per path for the app session.
- Library scanning currently covers local audio containers supported by lofty; control-bar Tooltip/Active are in place, Focus ring visuals are still incomplete.
