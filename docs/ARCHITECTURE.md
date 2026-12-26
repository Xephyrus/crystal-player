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
- Library persistence is accessed through the domain `MediaLibrary` port (`Arc<dyn MediaLibrary>`), implemented by `infrastructure::repositories::SqliteMediaLibrary`. Folder scan and local cover/probe use `MediaScanner` / `LocalMediaMetadata` (`FsMediaScanner` / `FsLocalMediaMetadata`). Process composition lives in `crystal-player-app::startup` (`create_default_engine` + dual SQLite + FS ports → `AppState::bootstrap`); `with_engine` defaults to domain `NullMediaScanner` / `NullLocalMediaMetadata`; tests that need real FS ports use `with_engine_and_library` (installs FS adapters under `cfg(test)`).
- Pure path/extension helpers and env-only platform dirs (`normalize_library_path`, `app_data_dir`, `default_music_dir`, `has_video_extension`, …) live in `crystal-player-common` (infrastructure re-exports for adapters). Application production code does not depend on the infrastructure crate; SQLite/FS adapters are composed in `crystal-player-app` (and application `dev-dependencies` for tests).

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
- **MpvEngine** (`--features mpv`): worker owns `libmpv2::Mpv`; most mutations use sync RPC, while media loads and video-target attach/detach use non-blocking `begin_*` / `poll_*` methods; getters read a cached snapshot. Natural EOF is detected from the observed `eof-reached` property because `keep-open=yes` pauses at the end without sending `EndFile(eof)`. Pure flag→state rules and terminal-state preservation (`Stopped`/`Error`) live in `crystal-player-engine/src/state_machine.rs` and are unit-tested.
- **Progress UI**: `AppShell` keeps a short timer pump while `Playing`; each tick polls `playback_snapshot()` and calls `cx.notify()`, including the final tick that leaves `Playing`, so `Ended`/`Paused` transitions repaint.
- `create_default_engine()` returns `DefaultEngine { engine, startup_notice }`: prefers mpv when the feature is on; on failure uses Mock and a UI-visible notice.
- Async engine errors can surface via `MediaEngine::take_runtime_error` into `status_message`.

## Media library, history and resume (Phase 4)

- `SqliteMediaLibrary` owns a mutex-guarded `rusqlite` connection. Schema migrations live in root `migrations/`; `crystal-player-infrastructure/build.rs` validates the `NNNN_name.sql` numbering, copies them into `OUT_DIR` and generates the embedded `MIGRATIONS` table (no `../../` include paths in Rust sources). `PRAGMA user_version` records the applied version.
- Tables: `media_items` (unique normalized `source_path`, title/artist/album, duration, cover path, `file_size_bytes` / `mtime_ms` fingerprints, UTC-ms timestamps), `playback_history_entries` (unique `source_path`, title, position/duration ms, last-played UTC ms), and `favorite_media` (`media_id` FK with cascade delete + `added_at_ms`). One history row per source path; history rows remain even if a library row is removed.
- Scanning: `PlaybackCommand::ScanLibrary(scope)` (`MusicFolder` / `DemoFolder` / `Folder`) starts a `crystal-library-scan` thread. The thread loads fingerprints under the root, runs `scanner::scan_media_folder` (extension prefilter + lofty probe; matching size/mtime skips re-probe), upserts changed rows, and prunes missing paths under the root only when `inventory_complete`. Results return over mpsc; `AppState::playback_snapshot()` polls that channel; the UI pump runs while `is_playing() || is_scanning || is_refreshing`. Drive roots are refused; Choose Folder is blocked while a scan is already running.
- Resume: `persist_current_progress()` (pause, stop, media switch, `AppState::drop`) writes `PlaybackProgress` for local files/URLs; `persist_current_progress_brief()` briefly waits on the fast IO lane for pause/stop/switch. Resume lookups read the in-memory `resume_positions` map seeded from the startup cache and updated optimistically on save; a loaded item seeks only when the position is older than 5 s and at least 5 s before the end (when duration is known) and skips unknown-duration streams.
- Favorites: `MediaLibrary::set_favorite` / `list_favorites` back a `ToggleFavorite(id)` command; `AppState` caches favorite ids and `LibraryEntryView.is_favorite` drives the Favorites page filter. Library rows use sibling play and star buttons rather than nested click targets.
- `AppState` carries `library_cache`, `history_cache`, `favorite_ids`, `library_message`, the in-flight scan receiver, `pending_load`, and async video-target pending/result state; `PlaybackSnapshot` exposes view-ready `LibraryEntryView` / `HistoryEntryView` rows, `is_scanning`, `is_refreshing`, `is_load_pending`, and video size/track flags.
- Phase 5.2 Windows video: UI child HWND + `SetVideoTarget` (`wid`/`vo=gpu`); `PlaybackSnapshot::video_size` / `has_video()`; detach before HWND destroy. Leaving Player hides the host but keeps the target bound; audio-only detaches/destroys it. Open Files skips clearly non-media extensions and lets the engine validate uncommon containers; library scans stay audio-only. See [ADR-002](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md).
- Phase 5.1 audio loop: `OpenPaths` / `OpenUrl` enqueue+play; session queue tables restore on attach without autoplay. The fast `crystal-library-io` lane serializes progress/session/cache reads/session restore/favorite writes; pause/stop/track-switch progress writes use a ~500ms brief barrier (autosave stays async) and resume positions are read from the in-memory `resume_positions` map (seeded from the worker-loaded cache, updated optimistically on save). Only `Drop` and initial cache/session loading barrier-wait the fast lane. A separate slow `crystal-library-upsert` lane runs Open Files probe + cover extraction + upsert, so it never delays those barriers. Progress/upsert/favorite completions set a dirty flag consumed by `playback_snapshot`, which coalesces to an async cache refresh (history rows update in-session). Covers are cached per path (including negative misses) for the app session on the GPUI background executor; scrub seek/volume skips cover scheduling; progress/volume tracks support drag scrub with seek throttling, finalizing an outside-window release at the last held-pointer position. `open_paths` skips clearly non-media extensions and tries remaining candidates asynchronously until one loads. Library/history playback and favorite toggles use the in-memory caches; toggles persist asynchronously through the fast lane.
- Known limits: folder scans cover lofty-supported audio containers plus recognized video extensions (video title = stem, duration/codec probed only when opened; uncommon containers go through Open Files). Remaining fast-lane sync waits (startup cache/session load and `Drop` final flush) still block on short worker RPCs (bounded by fast SQLite work, not probing; UI waits time out after 10 seconds with an error log / library message instead of hanging forever). Pause/stop/track-switch use a ~500ms brief barrier so a process kill is less likely to lose the last position. Optimistic favorite toggles are preserved while their fast-lane write is pending or another dirty refresh is queued, so a concurrent/stale cache reload cannot flash the old stars. Production opens two WAL connections so slow-lane upserts do not hold the fast-lane mutex. `MpvEngine` media loads and video target updates are non-blocking (start on the worker, poll results via `AppState::poll_engine`/the UI pump); `pending_load` holds the continuation action and engine commands are rejected until it settles, except `CancelLoad` (global control-bar Cancel Load button). `PlaybackSnapshot::is_load_pending` drives the button/`Loading…` label; canceled loads skip their action and show `Load canceled.`. Local loads still time out after ~15s and URL loads after ~8s; timeout, cancel or shutdown calls `stop`/`cancel_load` to abort the worker wait. Video target attach/detach is queued through `begin_set_video_target` and polled via `poll_video_target` from `playback_snapshot`/the UI pump instead of blocking render; leaving Player hides the host and keeps the target bound. `OpenPaths` skips clearly non-media extensions only; all other candidates are validated by the engine. Rescans skip unchanged size/mtime fingerprints and prune missing files under a root only when `inventory_complete`. Library paths are normalized (`/` separators; Windows ASCII-lowercase); drive roots are refused. Tag-only edits that preserve size/mtime are not re-probed. URL play is http(s) only (scheme normalized lowercase, host required, control characters rejected) with light Stream chrome; unknown-duration streams are not auto-resumed. The URL box is a paste preview, not a keyboard-editable field. See [ADR-003](decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md).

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
├── pending_load: PendingLoad (item + continuation action + cancelled flag)
├── video_target_pending / video_target_result / cache_reload_rx
├── library_message / in-flight scan receiver
└── PlaybackSnapshot (derived via poll + getters + cover overlay)
```

- Global navigation and playback live in `AppState`.
- `AppState` implementation is split by responsibility: `app_state.rs` (constructors/navigation/engine polling/snapshot), `app_state/commands.rs` (`PlaybackCommand` dispatch), `app_state/loading.rs` (async load state machine), `app_state/queue.rs` (audio/video queue lanes, views, auto-advance, duplicate-title disambiguation), `app_state/session.rs` (queue persistence/restore), and `app_state/library.rs` (library cache/scans/open actions). Unit tests share `app_state/tests.rs` helpers and group playback/open-path/session cases under `app_state/tests/{playback,open_paths,session}.rs`; deterministic async load tests live in `tests/async_load_state_machine.rs`.
- `AppShell` is split the same way: `app_shell.rs` (state/pump/input/actions), `app_shell/render.rs` (GPUI render), and `app_shell/video.rs` (video host attach/detach/bounds/fallback). AppState unit tests are grouped under `app_state/tests/{playback,open_paths,session}.rs`, and `library_io` tests have their own `library_io/tests.rs`.
- `AppState::settings` (`AppSettings`) is loaded from / persisted to TOML (`locale`, `appearance`, `advance_mode`). Render installs `i18n::set_locale(snapshot.settings.locale)` and the resolved theme before building UI; application-generated status copy goes through `status_messages` with the same locale. Changing language clears stale transient library copy.
- Thumbnail resolution lives in `crystal-player-infrastructure::metadata`: sidecar → embedded (lofty) → ffmpeg video frame → Windows Shell fallback (`platform::windows_thumbnail`, 24-bit BMP cache). The slow IO lane can refresh a missing video thumbnail via `update_thumbnail_path` without touching title / duration; `AppState::bootstrap` queues this backfill for local video rows. Queue views overlay cached library artwork and classify stream rows separately.
- Queue lanes: audio and video lanes are independent in memory; `PlaybackCommand::SelectQueueLane` switches the active lane without loading media, and `PlaybackSnapshot` exposes both lane counts for Playlist tabs. EOF auto-advance only runs when the active lane matches the playing media's lane, so browsing the other queue cannot start an unrelated item. Extension classification is optimistic: if a queue-navigation load reveals a video track in a container that was queued on the audio lane, `place_loaded_item_on_lane` moves that row (no duplicate) to the video lane and selects it; `PlaybackQueue::remove_by_source` keeps the remaining selection valid. Queue-local file badges use the lane as authoritative (streams keep the stream badge). `session_queue_snapshot` flattens the active lane first and the inactive lane second and stores an explicit `SessionQueueLane` per entry (migration 0004); legacy `NULL` rows fall back to extension classification at restore, and `session_state.current_index` re-selects the saved active item. `LoadDemo` looks up its row on the audio lane without swapping until the load succeeds, so a failed/canceled demo load leaves the current lane and selection intact. This avoids losing either lane on restart and avoids surprising queue swaps on failed loads.
- Queue editing: `PlaybackQueue::{remove, move_item, insert_at}` keep the current-row index consistent while editing; `RemoveQueueIndex`, `MoveQueueIndex`, `PlayQueueIndexNext` edit the active lane and persist the session. Library / history rows resolve through `library_item_for_id` / `history_item_for_id` and `enqueue_item`: append to the source's lane, or insert immediately after the current row when play-next applies (same-lane with a current item); queue-adding commands report a localized success status and `dispatch_playback` clears stale status before execution so that message survives.
- Library view state: `AppShell` keeps the transient query / search-active flag / sort / favorite filter; filtering and sorting are pure view functions over the immutable `PlaybackSnapshot.library` (no database round-trip). Playback keybindings are scoped to key context `CrystalPlayerShell`; searching switches the root context to `CrystalPlayerSearch`, disables those bindings, and a root `on_key_down` listener edits the query (typing, Backspace, Enter, Esc). `LibraryEntryView.duration_secs` supplies numeric sort keys while unknown durations sort last.
- Preferences and window state: `AppSettings` (TOML `settings.toml`) additionally persists volume, mute, playback speed, last navigation section, last non-maximized window geometry, and maximized flag; missing legacy fields deserialize to defaults and invalid numeric / geometry values are normalized. `AppState::bootstrap` applies the persisted engine volume / speed and navigation section. `AppShell` receives a composed `AppState`, tracks windowed bounds while rendering, and flushes preferences in `Drop` plus the platform should-close hook; `startup.rs` resolves saved bounds against a live display's visible area before `open_window`, falling back to the centered default if the geometry is invalid or off all displays.
- Scan lifecycle: `scan_media_folder_with_progress(root, fingerprints, on_progress, should_cancel)` is the scanner entry point; `scan_media_folder` remains a compatibility wrapper. Progress is an `Arc<Mutex<ScanProgressView>>` coalesced snapshot read by `poll_library_scan`, so polling never drains a per-file channel backlog. `CancelLibraryScan` sets an `Arc<AtomicBool>` checked during directory entry loops and before each probe; a cancelled result carries `library: None`, skips upsert/prune, and restores a localized cancelled message without touching existing library rows.
- Error presentation: `PlaybackCommandError` remains the English diagnostic error type (logs / tests use `Display`), while the UI path calls `status_messages::user_error(locale, &error)` at every status assignment. Known validation details (URL forms, scan roots, empty selection, already-running scan, pending load, demo missing) map to full localized strings; unknown low-level engine / storage details are appended to a localized category headline as a diagnostic suffix. Startup notices, runtime engine errors, stream failures, scan failures and Open Files skip details use the same helpers; folder-picker failures use `i18n::file_picker_failed`.
- External inputs: GPUI converts OS file drops to internal drag payloads typed `ExternalPaths`; the root view's `.on_drop` listener forwards them to `AppShell::open_dropped_files` and the standard `OpenPaths` pipeline. `main` parses positional arguments with `startup_paths_from_args` (flags skipped, `--open <path>` supported naturally) and `open_main_window` dispatches them through `open_startup_paths` once the shell exists. File extension association registration and single-instance forwarding are separate installer/runtime concerns, not done in the app code yet.
- Tracks: `MediaEngine::tracks()` returns `MediaTrack` rows (`Audio` / `Subtitle`, id, title, language, codec, selected, external). `MpvEngine` caches `backend::read_tracks` in `CachedSnapshot` and reads mpv property expansion (`track-list/count`, `track-list/N/{type,id,title,lang,codec,selected,external}`) without JSON parsing. Worker commands `SelectAudioTrack` sets `aid`, `SelectSubtitleTrack` sets `sid` or `"no"`, `AddSubtitleFile` invokes `sub-add <path> select`; each refreshes cached tracks. `PlaybackSnapshot.tracks` is copied for UI; Player exposes cycle buttons and a subtitle file picker (non-immersive).
- List rendering: Library / Favorites / History / Queue use `uniform_list` so only visible index ranges construct rows (closures capture cloned entry vectors and Rc handlers; Library/Favorites rows must remain uniform height, History/Queue rows include spacing margins). Home recent (8-row cap) and Settings remain bounded scroll containers. `aria_label` is set from tooltip text on common icon buttons and from titles on queue / library selectable areas; major buttons are `.focusable().tab_stop(true).focus_visible(...)` with an accent focus border and rely on GPUI's automatic Enter/Space keyboard click synthesis.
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
- Opt-in headless real-backend smoke tests (requires a local libmpv DLL + MSVC `mpv.lib`; not run in CI) — or one-shot `pwsh -File .\scripts\check.ps1 -MpvSmoke`:

  ```powershell
  . .\scripts\setup-mpv-windows.ps1
  $env:CRYSTAL_MPV_SMOKE = '1'
  cargo test -p crystal-player-application --features crystal-player-engine/mpv --test mpv_runtime_smoke -- --nocapture
  ```

Application smoke drives the real `MpvEngine` through `AppState` with a generated 4-second WAV: playback position advance, natural EOF → `Ended`, replay after `Ended`, `Stopped` persistence, and queue auto-advance; it also checks sidecar cover exclusion and real lavfi video-track detection. UI smoke opens a real GPU video surface in a `VideoHost` child HWND under a private hidden / off-screen test parent and checks non-blocking attach/poll, frame size, and detach. It is manual-only (`pwsh -File .\scripts\check.ps1 -UiSmoke`) because the old smoke attached a visible video child to `GetDesktopWindow()`, which triggered DWM thumbnail / taskbar composition glitches; the current hidden popup parent avoids that. Save work before running; recovery if needed: `Win+Ctrl+Shift+B` graphics reset, then `Win+L` lock/unlock, then sign out / restart. The small DeepSeek Harness black rectangle seen after a DWM incident disappeared after a full restart, so it is not asserted to be an independent DeepSeek/Chromium bug. Both smoke processes have process-tree timeouts. Without `CRYSTAL_MPV_SMOKE=1` tests return immediately.
- Integration test [`crates/crystal-player-application/tests/async_load_state_machine.rs`](../crates/crystal-player-application/tests/async_load_state_machine.rs) uses `DeferredLoadEngine` for deterministic async-load coverage: pending LoadDemo/pending-command rejection, async OpenPaths retry after failure, async OpenUrl failure without queue pollution, and CancelLoad discarding the pending action.
- Phase 4 / 4.1 / 5.1 tests use in-memory SQLite: migration idempotency (fingerprints + session queue), library/history/favorite/session repository operations, scanner recursion/unchanged skip, incomplete-walk prune guard, path-normalization matching, background scan/rescan/prune, drive-root refusal, OpenPaths/OpenUrl validation, session restore without autoplay, metadata overlay and resume. The app composition root opens the per-user database; tests inject an in-memory library so they never touch real app data.
- Repository and scanner unit tests live in `repositories/tests.rs` / `scanner/tests.rs`; AppState playback/open-path/session tests are grouped under `app_state/tests/`, with `library_io/tests.rs` covering the fast/slow IO lanes. `mpv/worker.rs` delegates command handling to `mpv/worker/commands.rs`; `mpv/handle.rs` shares async reply polling through `poll_reply`.

## Related decisions

- [ADR-001-MEDIA-ENGINE-SELECTION.md](decisions/ADR-001-MEDIA-ENGINE-SELECTION.md)
- [ADR-002-VIDEO-RENDERING-STRATEGY.md](decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)
