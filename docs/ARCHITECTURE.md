# Architecture

Crystal Player uses a **Cargo Workspace modular monolith** with four responsibility layers. Authoritative constraints live in [AGENTS.md](../AGENTS.md); this document expands module design for humans.

## Layers

| Layer | Crate(s) | Responsibility | May depend on GPUI? |
|-------|----------|----------------|---------------------|
| Presentation | `crystal-player-ui`, `crystal-player-app` (wiring) | Windows, views, theme, interaction | Yes |
| Application | `crystal-player-application` | Commands, orchestration, app state | No |
| Domain | `crystal-player-domain` | Media/playback models and rules | No |
| Infrastructure | `crystal-player-infrastructure`, engine backends | SQLite, FS, scanner, libmpv FFI | No |

## Crate dependency graph

```text
crystal-player-app
├── crystal-player-ui
│   └── crystal-player-application
│       ├── crystal-player-domain
│       ├── crystal-player-engine
│       │   └── crystal-player-domain
│       └── crystal-player-infrastructure   # cover art (Phase 3.3+)
│           └── crystal-player-common
└── crystal-player-engine                   # feature `mpv` forwarding

* ──► crystal-player-common
```

Rules:

- Domain never imports GPUI, SQLite, or libmpv types.
- UI never opens SQLite or holds libmpv pointers.
- Application depends on `MediaEngine` via `Box<dyn MediaEngine>` (Phase 1.1+). Concrete backends stay behind the trait; `AppState::with_engine` supports injection in tests.
- Known Phase 3.3 coupling: `crystal-player-application` calls `crystal_player_infrastructure::resolve_cover_path` directly and runs cover resolution on the UI thread. Moving cover resolution behind an application port / background task is follow-up debt.

## Runtime communication

```text
GPUI View
  → PlaybackCommand / navigation
  → AppState (crystal-player-application)
  → MediaEngine (MockEngine | MpvEngine handle)
       ↳ MpvEngine: cmd channel → media worker → libmpv
       ↳ shared CachedSnapshot + throttled PlayerEvent
  → PlaybackSnapshot → cx.notify()
```

- **MockEngine** (default / CI): runs on the UI thread; wall-clock progress.
- **MpvEngine** (`--features mpv`): worker owns `libmpv2::Mpv`; handle uses sync RPC for mutations and cached getters. Natural EOF is detected from the observed `eof-reached` property because `keep-open=yes` pauses at the end without sending `EndFile(eof)`. Pure flag→state rules and terminal-state preservation (`Stopped`/`Error`) live in `crystal-player-engine/src/state_machine.rs` and are unit-tested.
- **Progress UI**: `AppShell` keeps a short timer pump while `Playing`; each tick polls `playback_snapshot()` and calls `cx.notify()`, including the final tick that leaves `Playing`, so `Ended`/`Paused` transitions repaint.
- `create_default_engine()` returns `DefaultEngine { engine, startup_notice }`: prefers mpv when the feature is on; on failure uses Mock and a UI-visible notice.
- Async engine errors can surface via `MediaEngine::take_runtime_error` into `status_message`.

## State ownership

```text
AppState
├── NavigationState
├── engine: Box<dyn MediaEngine>
├── queue: PlaybackQueue
├── status_message (optional UI feedback)
├── auto_advanced_from / playing_thumbnail
└── PlaybackSnapshot (derived via poll + getters + cover overlay)
```

- Global navigation and playback live in `AppState`.
- Page-local ephemeral UI state stays in the page view.
- Playback has a single source of truth; controls must not fork conflicting `is_playing` flags.
- User-visible command failures are stored in `status_message` and shown in the control bar.

## Key types

| Type | Crate | Role |
|------|-------|------|
| `PlaybackState` | domain | Lifecycle enum |
| `MediaSource` / `MediaItem` | domain | What to play |
| `MediaEngine` | engine | Playback port |
| `MockEngine` / `MpvEngine` | engine | Backends (mpv behind feature) |
| `create_default_engine` | engine | Startup factory + mpv→mock fallback |
| `PlayerEvent` | engine | Engine → app notifications |
| `PlaybackCommand` | application | UI → app intents |
| `AppShell` | ui | Root GPUI view |

## Testing

- Default gate (same as CI): `pwsh -File .\scripts\check.ps1` — fmt, check, clippy (default and `crystal-player-app/mpv` without linking), and Mock-based workspace tests.
- Opt-in real-backend smoke test (requires a local libmpv DLL + MSVC `mpv.lib`; not run in CI):

  ```powershell
  . .\scripts\setup-mpv-windows.ps1
  $env:CRYSTAL_MPV_SMOKE = '1'
  cargo test -p crystal-player-application --features crystal-player-engine/mpv --test mpv_runtime_smoke -- --nocapture
  ```

  It drives the real `MpvEngine` through `AppState` with a generated 4-second WAV: playback position advance, natural EOF → `Ended`, replay after `Ended`, `Stopped` persistence, and queue auto-advance. Without `CRYSTAL_MPV_SMOKE=1` the test returns immediately.

## Related decisions

- [ADR-001-MEDIA-ENGINE-SELECTION.md](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md)
- [ADR-002-VIDEO-RENDERING-STRATEGY.md](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)
