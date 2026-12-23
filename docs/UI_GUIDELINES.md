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

Phase 3.1–3.3 control bar: progress/volume tracks, stop/mute/seek/prev/next, speed cycle button, and `status_message` for failures. Player shows cover art via GPUI `img` when `MediaItem.thumbnail` is set; Playlist shows the in-memory queue. Global shortcuts on `AppShell`: `Space` / arrows / `M` / `S` / `N` / `P` / `F` (fullscreen) / `[` `]` (speed).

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

## State

- Shared playback/navigation: `AppState` in application layer (`Box<dyn MediaEngine>` + optional status message).
- UI reads `PlaybackSnapshot`; it does not own a parallel play/pause boolean.
- While Playing, `AppShell` may schedule a short timer to `cx.notify()` so progress labels update.
- Page-local UI only in the view.
- No libmpv / SQLite access from components.
