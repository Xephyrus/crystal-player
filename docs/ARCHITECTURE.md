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
│       └── crystal-player-infrastructure   # cover art, SQLite library, scanner
│           ├── crystal-player-domain
│           └── crystal-player-common
└── crystal-player-engine                   # feature `mpv` forwarding

* ──► crystal-player-common
```

Rules:

- Domain never imports GPUI, SQLite, or libmpv types.
- UI never opens SQLite or holds libmpv pointers.
- Application depends on `MediaEngine` via `Box<dyn MediaEngine>` (Phase 1.1+). Concrete backends stay behind the trait; `AppState::with_engine` supports injection in tests.
- Library persistence is accessed through the domain `MediaLibrary` port (`Arc<dyn MediaLibrary>`), implemented by `infrastructure::repositories::SqliteMediaLibrary`. `AppState::with_engine_and_library` supports hermetic in-memory injection in tests.
- Known coupling: `crystal-player-application` still calls `crystal_player_infrastructure::resolve_cover_path` / `scan_media_folder` directly (the scanner thread and UI background executor keep the actual cover probing off the UI thread). Moving these behind ports is follow-up debt.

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

## Media library, history and resume (Phase 4)

- `SqliteMediaLibrary` owns a mutex-guarded `rusqlite` connection. Schema migrations live in root `migrations/`; `crystal-player-infrastructure/build.rs` validates the `NNNN_name.sql` numbering, copies them into `OUT_DIR` and generates the embedded `MIGRATIONS` table (no `../../` include paths in Rust sources). `PRAGMA user_version` records the applied version.
- Tables: `media_items` (unique normalized `source_path`, title/artist/album, duration, cover path, `file_size_bytes` / `mtime_ms` fingerprints, UTC-ms timestamps), `playback_history_entries` (unique `source_path`, title, position/duration ms, last-played UTC ms), and `favorite_media` (`media_id` FK with cascade delete + `added_at_ms`). One history row per source path; history rows remain even if a library row is removed.
- Scanning: `PlaybackCommand::ScanLibrary(scope)` (`MusicFolder` / `DemoFolder` / `Folder`) starts a `crystal-library-scan` thread. The thread loads fingerprints under the root, runs `scanner::scan_media_folder` (extension prefilter + lofty probe; matching size/mtime skips re-probe), upserts changed rows, and prunes missing paths under the root only when `inventory_complete`. Results return over mpsc; `AppState::playback_snapshot()` polls that channel; the UI pump runs while `is_playing() || is_scanning || is_refreshing`. Drive roots are refused; Choose Folder is blocked while a scan is already running.
- Resume: `persist_current_progress()` (pause, stop, media switch, `AppState::drop`) writes `PlaybackProgress` for local files. `load_media()` consults `resume_position(path)` and seeks only when the position is older than 5 s and at least 5 s before the end (when duration is known).
- Favorites: `MediaLibrary::set_favorite` / `list_favorites` back a `ToggleFavorite(id)` command; `AppState` caches favorite ids and `LibraryEntryView.is_favorite` drives the Favorites page filter. Library rows use sibling play and star buttons rather than nested click targets.
- `AppState` carries `library_cache`, `history_cache`, `favorite_ids`, `library_message`, and the in-flight scan receiver; `PlaybackSnapshot` exposes view-ready `LibraryEntryView` / `HistoryEntryView` rows and `is_scanning`.
- Phase 5.1 audio loop: `OpenPaths` / `OpenUrl` enqueue+play; session queue tables restore on attach without autoplay. The fast `crystal-library-io` lane serializes progress/session/cache reads/session restore/favorite writes; pause/stop/track-switch progress writes use a ~500ms brief barrier (autosave stays async) and resume positions are read from the in-memory `resume_positions` map (seeded from the worker-loaded cache, updated optimistically on save). Only `Drop` and initial cache/session loading barrier-wait the fast lane. A separate slow `crystal-library-upsert` lane runs Open Files probe + cover extraction + upsert, so it never delays those barriers. Progress/upsert/favorite completions set a dirty flag consumed by `playback_snapshot`, which coalesces to an async cache refresh (history rows update in-session). Covers are cached per path (including negative misses) for the app session on the GPUI background executor; scrub seek/volume skips cover scheduling; progress/volume tracks support drag scrub with seek throttling, finalizing an outside-window release at the last held-pointer position. `open_paths` filters non-audio extensions first, then tries audio-extension candidates until one loads. Library/history playback and favorite toggles use the in-memory caches; toggles persist asynchronously through the fast lane.
- Known limits: only lofty-supported audio containers are scanned. Remaining fast-lane sync waits (startup cache/session load and `Drop` final flush) still block on short worker RPCs (bounded by fast SQLite work, not probing; UI waits time out after 10 seconds with an error log / library message instead of hanging forever). Pause/stop/track-switch use a ~500ms brief barrier so a process kill is less likely to lose the last position. Optimistic favorite toggles are preserved while their fast-lane write is pending or another dirty refresh is queued, so a concurrent/stale cache reload cannot flash the old stars. Production opens two WAL connections so slow-lane upserts do not hold the fast-lane mutex. `MpvEngine::load` remains synchronous on the UI thread; local loads wait up to 15s and URL loads up to 8s (with matching `network-timeout`), then `stop` aborts the in-flight load — full async load is still pending. `OpenPaths` drops non-audio extensions first, then tries audio-extension candidates until one loads. Rescans skip unchanged size/mtime fingerprints and prune missing files under a root only when `inventory_complete`. Library paths are normalized (`/` separators; Windows ASCII-lowercase); drive roots are refused. Tag-only edits that preserve size/mtime are not re-probed. URL play is http(s) only (scheme normalized lowercase, host required, control characters rejected) with light Stream chrome; unknown-duration streams are not auto-resumed. The URL box is a paste preview, not a keyboard-editable field. See [ADR-003](decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md).

## State ownership

```text
AppState
├── NavigationState
├── engine: Box<dyn MediaEngine>
├── queue: PlaybackQueue
├── status_message (optional UI feedback)
├── auto_advanced_from / playing_item (sticky metadata overlay)
├── library: Option<Arc<dyn MediaLibrary>> + cached library/history/favorite state
├── library_io: Option<LibraryIoQueue> (serial progress/session/cache worker)
├── library_message / in-flight scan + cache-reload receivers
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
| `MediaLibrary` / `LibraryMedia` | domain | Persistence port and library/history models |
| `SqliteMediaLibrary` | infrastructure | SQLite implementation + migrations + async scan |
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
- Phase 4 / 4.1 / 5.1 tests use in-memory SQLite: migration idempotency (fingerprints + session queue), library/history/favorite/session repository operations, scanner recursion/unchanged skip, incomplete-walk prune guard, path-normalization matching, background scan/rescan/prune, drive-root refusal, OpenPaths/OpenUrl validation, session restore without autoplay, metadata overlay and resume. `AppState::new()` opens the per-user database; tests inject an in-memory library so they never touch real app data.

## Related decisions

- [ADR-001-MEDIA-ENGINE-SELECTION.md](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md)
- [ADR-002-VIDEO-RENDERING-STRATEGY.md](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)
