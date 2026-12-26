# ADR-003: Local Library Persistence and Resume

## Status

Accepted — Phase 4 / 4.1 / 5.1 implementation (media library, playback history,
resume, favorites, incremental rescan, prune, folder picker, session queue, and
two-lane `crystal-library-io` / `crystal-library-upsert` workers).

## Context

Phases 1–3 keep playback state and the queue in memory only. Phase 4 needs a
local media library, playback history, and resume positions that survive an
application restart. At the same time the layering rules require that UI code
must not touch SQLite directly and that scanning must not block the UI thread.

## Decision

1. **Storage engine**: SQLite through `rusqlite` with the `bundled` feature. The
   database file is `crystal_player.db` under the per-user app-data directory
   (`%APPDATA%\crystal-player` on Windows; platform paths are centralized in
   `crystal-player-common::app_data_dir`, re-exported by infrastructure).
2. **Migrations**: schema files live in `/migrations` and are embedded in the
   binary. `crystal-player-infrastructure/build.rs` reads and validates the
   `NNNN_name.sql` files (positive, contiguous versions), copies them into
   `OUT_DIR`, and generates the `MIGRATIONS` table included by the database
   module; adding a migration file requires no Rust path edits.
   `PRAGMA user_version` records the applied version; the first migration is
   `migrations/0001_phase4_media_library.sql`. Timestamps are UTC Unix
   milliseconds; progress/duration values are milliseconds.
3. **Tables**: `media_items` holds the local catalog keyed by unique
   `source_path` (title/artist/album, duration, cover path, added/updated
   timestamps). `playback_history_entries` holds one row per `source_path`
   (title, position, duration, last-played timestamp) so history does not
   disappear if a library row is removed. `favorite_media` stores one row per
   favorited `media_items.id` with an `added_at_ms` (foreign key cascade on
   delete).
4. **Ports and ownership**: the domain crate defines the `MediaLibrary`
   persistence port plus `LibraryMedia` / `PlaybackHistoryEntry` /
   `PlaybackProgress` / `ScannedMedia` models. Infrastructure implements it
   with `SqliteMediaLibrary` (a mutex-guarded connection). `AppState` holds
   `Option<Arc<dyn MediaLibrary>>` and talks only to the port; GPUI views read
   `PlaybackSnapshot` rows.
5. **Scanning**: `infrastructure::scanner::scan_media_folder` recursively
   walks a folder on a dedicated `crystal-library-scan` thread, filters known
   audio container extensions, then probes files with `lofty` (so extension
   alone never decides inclusion) and resolves covers in that worker. Results
   are upserted by `source_path`; the application polls a channel and the UI
   progress pump keeps running while a scan is in flight. Entry points:
   Library page buttons "Scan Music Folder" (platform Music folder),
   "Scan Demo" (bundled demo folder), and "Choose Folder" (system directory
   picker → `LibraryScanScope::Folder`).
6. **History and resume**: progress is saved on pause, stop, media switch and
   `AppState` drop. On load, a saved position is auto-applied only when it is
   greater than 5 seconds and (when duration is known) at least 5 seconds away
   from the end. Applying resume and recording history happen in application
   state, not in the engine.
7. **Favorites**: Library rows use a sibling ☆/★ button (not a nested click
   target) to call `MediaLibrary::set_favorite`; `AppState` caches favorite ids
   and the Favorites page reuses the same row component, filtering
   `PlaybackSnapshot.library` by `is_favorite`.

## Consequences

### Positive

- Library and resume survive restarts without UI/database coupling.
- Schema changes are versioned through tracked migrations rather than ad-hoc SQL.
- Scans and cover extraction run off the UI thread, with background completion
  polled through the existing progress pump.

### Negative / known limits

- The bundled SQLite dependency increases compile time and binary size.
- Scanning remains on its own `crystal-library-scan` thread. The fast
  `crystal-library-io` lane serializes progress, session, library/history/
  favorites cache reads and session restore; the slow `crystal-library-upsert`
  lane runs Open Files probe + cover extraction + upsert so pause/stop/switch/
  `Drop` barriers never wait for file probing. Progress saves for pause/stop/
  switch are asynchronous enqueues; resume positions come from the in-memory
  `resume_positions` map (seeded at startup and updated optimistically when
  saving), removing the per-load resume RPC. Only initial cache/session loading
  and the `Drop` final flush barrier-wait the fast lane. The UI keeps
  in-memory caches: progress/upsert/favorite completion sets a dirty flag,
  `playback_snapshot` coalesces async cache refresh, and the pump also runs
  while `is_refreshing`.
- `lofty` covers common audio containers. Folder scans also add recognized video
  extensions with a stem title and cover resolution (sidecar / embedded / FFmpeg
  video frame / Windows Shell fallback); video duration and codec metadata probing
  are still pending.
- Phase 4.1 stores `file_size_bytes` / `mtime_ms` on `media_items` so rescans
  skip unchanged files, prune rows missing under the scanned root, and expose
  a Library “Choose Folder” picker (`LibraryScanScope::Folder`). Prune runs only
  when `ScanReport.inventory_complete` is true; incomplete walks (unreadable
  subtrees) skip prune and surface that in the library status message.
- Library path keys are normalized (`\` → `/`, Windows ASCII-lowercase) so
  fingerprints and prune stay stable across picker/shell path variants. Drive
  roots are rejected; Choose Folder is blocked while a scan is already running.
- Phase 5.1 adds `session_queue_entries` / `session_state` (migration 0003) so
  the in-memory queue restores across restarts without autoplay; progress and
  session writes are asynchronous through `crystal-library-io`. Since the audio
  and video queue lanes are separate, `session_queue_snapshot` flattens the
  active lane first and the inactive lane second in the entry list and stores
  an explicit lane per entry (migration 0004 adds
  `session_queue_entries.lane`; legacy rows are `NULL` and fall back to source
  extension classification). Restore uses that lane and
  `session_state.current_index` to re-select the saved active item, so an
  engine-confirmed video in an unusual container is not reclassified as audio.
  http(s) URLs
  share the history key space and surface light Stream chrome in Player /
  History (not a full streaming console). Schemes are normalized lowercase,
  hosts are required, control characters are rejected, unknown-duration
  streams skip auto-resume, and the URL area is a paste preview rather than a
  keyboard editor. `OpenPaths` only skips clearly non-media extensions, then
  tries the remaining candidates asynchronously until one loads successfully
  before mutating the queue (remaining candidates enqueue without a pre-load).
  `AppShell` keeps per-path cover
  results (including misses) for the app session; re-loading the same local
  path reapplies the cached cover.

## Related

- [ARCHITECTURE.md](../ARCHITECTURE.md)
- [MAIN.md](../MAIN.md) — Phase 4
- [MEDIA_ENGINE.md](../MEDIA_ENGINE.md)
- Migrations: [0001_phase4_media_library.sql](../../migrations/0001_phase4_media_library.sql),
  [0002_media_item_fingerprints.sql](../../migrations/0002_media_item_fingerprints.sql),
  [0003_session_queue.sql](../../migrations/0003_session_queue.sql)
