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

Phase 3.1–3.3 control bar: progress/volume tracks, stop/mute/seek/prev/next, speed cycle button, and `status_message` for failures. Action buttons get explicit stable IDs from the caller (`control_button(id, label, …)`) so Play/Pause, Mute/Unmute and speed label changes never change element identity or collide with sibling buttons. Progress/volume tracks currently respond to mouse-down/click only — drag scrubbing is not implemented yet. Player shows cover art via GPUI `img` when `MediaItem.thumbnail` is set; Playlist shows the in-memory queue. Global shortcuts on `AppShell`: `Space` / arrows / `M` / `S` / `N` / `P` / `F` (fullscreen) / `[` `]` (speed).

Library (Phase 4 / 4.1) shows the SQLite-backed local catalog with `Scan Music Folder` / `Scan Demo` / `Choose Folder` buttons, scan status text (imported/unchanged/skipped/pruned counts; incomplete walks note that prune was skipped), and rows split into a clickable play area (`library-play-{id}`) plus a sibling ☆/★ favorite toggle (`library-favorite-{id}` — sibling targets avoid nested click bubbling); all scan buttons disable while a scan is in progress. `Choose Folder` opens the platform directory picker (`App::prompt_for_paths`, directories only) and scans via `LibraryScanScope::Folder`; it is blocked while a scan is already running, and drive roots are refused with a `library_message`. History shows the most recent progress rows (`history-{id}`) with a `position / duration` label; clicking a row resumes it. Favorites shows the same row component filtered by `LibraryEntryView.is_favorite`. Library/history messages live in `PlaybackSnapshot.library_message` and are separate from playback errors.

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

Current gaps: control buttons are text buttons without tooltips, and active/focused styling is minimal; these still need to be filled in to match the states above.

## State

- Shared playback/navigation: `AppState` in application layer (`Box<dyn MediaEngine>` + optional status message).
- UI reads `PlaybackSnapshot`; it does not own a parallel play/pause boolean.
- `AppShell` runs a ~250 ms timer pump while the snapshot is `is_playing() || is_scanning`. Each tick calls `playback_snapshot()` and `cx.notify()`, including the final tick that leaves that active set, so progress, `Ended`/`Paused`, and scan-completion repaint. The pump stops itself once neither condition holds.
- Page-local UI only in the view.
- No libmpv / SQLite access from components.

## Known limitations (after Phase 3.3)

- Letter shortcuts are global with no text-input context isolation yet (settings/search inputs will need to be excluded).
- No video surface yet: Player shows cover artwork / now-playing placeholders; see ADR-002.
- Cover resolution on the LoadDemo path (including lofty tag probing) still runs synchronously on the UI thread; the library scanner resolves covers on its background thread.
- Library scanning currently covers local audio containers supported by lofty; drag scrubbing is not implemented.
