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
  └── crystal-player-application   (via UI / later direct wiring)

crystal-player-ui
  └── crystal-player-application

crystal-player-application
  ├── crystal-player-domain
  └── crystal-player-engine

crystal-player-engine
  └── crystal-player-domain

crystal-player-infrastructure   (Phase 4+)
  └── crystal-player-domain

* ──► crystal-player-common
```

Rules:

- Domain never imports GPUI, SQLite, or libmpv types.
- UI never opens SQLite or holds libmpv pointers.
- Application depends on `MediaEngine` via `Box<dyn MediaEngine>` (Phase 1.1+). Concrete backends stay behind the trait; `AppState::with_engine` supports injection in tests.

## Runtime communication (target)

```text
GPUI View
  → PlaybackCommand / navigation
  → AppState (crystal-player-application)
  → command channel (Phase 2+)
  → Media worker thread
  →   MediaEngine (libmpv / mock)
  → PlayerEvent
  → AppState snapshot update → cx.notify()
```

Phase 1.x uses **synchronous** command execution on the UI thread against `MockEngine` only. `AppShell` runs a short timer pump while `Playing` so progress labels refresh. Blocking media work must move off the UI thread before real mpv integration.

## State ownership

```text
AppState
├── NavigationState
├── engine: Box<dyn MediaEngine>
├── status_message (optional UI feedback)
└── PlaybackSnapshot (derived via poll + getters)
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
| `PlayerEvent` | engine | Engine → app notifications |
| `PlaybackCommand` | application | UI → app intents |
| `AppShell` | ui | Root GPUI view |

## Related decisions

- [ADR-001-MEDIA-ENGINE-SELECTION.md](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md)
- Future: `ADR-002-VIDEO-RENDERING-STRATEGY.md`
