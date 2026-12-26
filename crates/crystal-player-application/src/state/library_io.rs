//! Two-lane library IO: a fast serial cache/progress/session lane plus a slow
//! probe/cover/upsert lane so UI-visible flushes never wait for file probing.

use crystal_player_domain::{
    LibraryError, LibraryMedia, LocalMediaMetadata, MediaLibrary, PlaybackHistoryEntry,
    PlaybackProgress, ScannedMedia, SessionQueue,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
use tracing::{error, warn};

/// Upper bound for UI-thread waits on the fast lane (startup reads, barriers,
/// and the final Drop flush). A wedged worker must not freeze the app forever.
const IO_WAIT_TIMEOUT: Duration = Duration::from_secs(10);

/// Short wait used when pausing / stopping so the last position is more likely
/// to reach disk before a process kill, without freezing the UI for the full
/// Drop timeout.
const IO_BRIEF_WAIT_TIMEOUT: Duration = Duration::from_millis(500);

/// Snapshot of library/history/favorites lists loaded on the IO worker.
#[derive(Debug, Default, Clone)]
pub(crate) struct LibraryCacheSnapshot {
    pub library: Vec<LibraryMedia>,
    pub history: Vec<PlaybackHistoryEntry>,
    pub favorite_ids: HashSet<i64>,
    /// Saved resume positions keyed by normalized source path / raw URL key.
    pub resume_positions: HashMap<PathBuf, Duration>,
    pub message: Option<String>,
}

enum LibraryIoJob {
    Progress(PlaybackProgress),
    Session(SessionQueue),
    /// Add or remove a library favorite.
    SetFavorite {
        media_id: i64,
        is_favorite: bool,
    },
    /// Delete one history row by id.
    DeleteHistory {
        id: i64,
    },
    /// Delete every history row.
    ClearHistory,
    /// Remove a library row whose local source file is missing.
    RemoveMediaByPath(PathBuf),
    /// Persist a user-captured cover path for an existing media row.
    SetThumbnail {
        path: PathBuf,
        thumbnail: PathBuf,
    },
    /// Load library / history / favorites lists for UI caches.
    LoadCaches(Sender<LibraryCacheSnapshot>),
    /// Load the persisted session queue.
    LoadSession(Sender<Result<SessionQueue, LibraryError>>),
    /// Blocks the caller until previously queued jobs have finished.
    Barrier(Sender<()>),
}

enum LibraryUpsertJob {
    /// Probe metadata and upsert opened media.
    Upsert(Vec<PathBuf>),
    /// Resolve only a missing video thumbnail for an existing row.
    RefreshThumbnail(PathBuf),
}

/// Fast-lane worker for progress, session, favorites and cache reads.
///
/// Sync paths enqueue then wait on a barrier only for this fast lane; the slow
/// probe/upsert lane has its own thread and dirty/pending signals.
#[derive(Debug)]
pub(crate) struct LibraryIoQueue {
    tx: Sender<LibraryIoJob>,
    /// Slow probing / cover extraction / upsert lane, isolated from progress
    /// and session flushes so UI-visible flushes never wait for file probing.
    upsert_tx: Sender<LibraryUpsertJob>,
    library_dirty: Arc<AtomicBool>,
    pending_upserts: Arc<AtomicUsize>,
    /// Favorite toggles still in the fast-lane queue or executing. While > 0,
    /// cache reloads must not overwrite optimistic `favorite_ids`.
    pending_favorite_writes: Arc<AtomicUsize>,
}

impl LibraryIoQueue {
    /// Starts both lanes on the same [`MediaLibrary`] handle (tests / single DB).
    #[cfg(test)]
    pub(crate) fn start(library: Arc<dyn MediaLibrary>) -> Self {
        Self::start_lanes(
            Arc::clone(&library),
            library,
            Arc::new(crystal_player_domain::NullLocalMediaMetadata),
        )
    }

    /// Starts the fast lane and slow upsert lane on separate library handles.
    ///
    /// Production file databases should pass two connections to the same path
    /// (WAL) so a long upsert does not hold the mutex that progress writes need.
    /// In-memory tests must keep sharing one handle so both lanes see one DB.
    pub(crate) fn start_lanes(
        library: Arc<dyn MediaLibrary>,
        upsert_library: Arc<dyn MediaLibrary>,
        local_metadata: Arc<dyn LocalMediaMetadata>,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<LibraryIoJob>();
        let library_dirty = Arc::new(AtomicBool::new(false));
        let dirty = Arc::clone(&library_dirty);
        let pending_favorite_writes = Arc::new(AtomicUsize::new(0));
        let pending_favorites = Arc::clone(&pending_favorite_writes);
        if let Err(error) = std::thread::Builder::new()
            .name("crystal-library-io".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    match job {
                        LibraryIoJob::Progress(progress) => {
                            match library.record_progress(&progress) {
                                Ok(()) => dirty.store(true, Ordering::Release),
                                Err(error) => warn!(%error, "failed to save playback progress"),
                            }
                        }
                        LibraryIoJob::Session(session) => {
                            if let Err(error) = library.save_session_queue(&session) {
                                warn!(%error, "failed to save session queue");
                            }
                        }
                        LibraryIoJob::SetFavorite {
                            media_id,
                            is_favorite,
                        } => {
                            if let Err(error) = library.set_favorite(media_id, is_favorite) {
                                warn!(%error, "failed to update favorite");
                            }
                            // Drop the pending count before dirty so a concurrent
                            // reload sees either "still pending" or the new DB row.
                            pending_favorites.fetch_sub(1, Ordering::AcqRel);
                            // Success or failure: refresh caches so the UI reflects DB truth.
                            dirty.store(true, Ordering::Release);
                        }
                        LibraryIoJob::DeleteHistory { id } => {
                            match library.delete_history_entry(id) {
                                Ok(_) => dirty.store(true, Ordering::Release),
                                Err(error) => warn!(%error, id, "failed to delete history entry"),
                            }
                        }
                        LibraryIoJob::ClearHistory => match library.clear_history() {
                            Ok(_) => dirty.store(true, Ordering::Release),
                            Err(error) => warn!(%error, "failed to clear history"),
                        },
                        LibraryIoJob::RemoveMediaByPath(path) => {
                            match library.remove_media_by_path(&path) {
                                Ok(_) => dirty.store(true, Ordering::Release),
                                Err(error) => {
                                    warn!(%error, path = %path.display(), "failed to remove missing media row")
                                }
                            }
                        }
                        LibraryIoJob::SetThumbnail { path, thumbnail } => {
                            match library.set_user_thumbnail_path(&path, Some(&thumbnail)) {
                                Ok(()) => dirty.store(true, Ordering::Release),
                                Err(error) => {
                                    warn!(%error, path = %path.display(), "failed to persist captured cover")
                                }
                            }
                        }
                        LibraryIoJob::LoadCaches(reply) => {
                            let _ = reply.send(load_cache_snapshot(library.as_ref()));
                        }
                        LibraryIoJob::LoadSession(reply) => {
                            let _ = reply.send(library.load_session_queue());
                        }
                        LibraryIoJob::Barrier(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })
        {
            error!(%error, "failed to start crystal-library-io worker");
        }

        // Slow lane: lofty probe + cover extraction + SQLite upsert. Keeping
        // this off the fast lane is what stops a pause/stop/next action from
        // waiting for all newly opened files to be probed.
        let (upsert_tx, upsert_rx) = mpsc::channel::<LibraryUpsertJob>();
        let upsert_dirty = Arc::clone(&library_dirty);
        let pending_upserts = Arc::new(AtomicUsize::new(0));
        let upsert_pending = Arc::clone(&pending_upserts);
        let upsert_metadata = Arc::clone(&local_metadata);
        if let Err(error) = std::thread::Builder::new()
            .name("crystal-library-upsert".into())
            .spawn(move || {
                while let Ok(job) = upsert_rx.recv() {
                    match job {
                        LibraryUpsertJob::Upsert(paths) => {
                            let items: Vec<ScannedMedia> = paths
                                .iter()
                                .filter_map(|path| upsert_metadata.probe_local_media(path))
                                .collect();
                            if !items.is_empty() {
                                match upsert_library.upsert_scanned_media(&items) {
                                    Ok(_) => upsert_dirty.store(true, Ordering::Release),
                                    Err(error) => {
                                        warn!(%error, "failed to upsert opened media into library")
                                    }
                                }
                            }
                        }
                        LibraryUpsertJob::RefreshThumbnail(path) => {
                            let Some(thumbnail) = upsert_metadata.resolve_cover_path(&path) else {
                                // Keep the icon placeholder; the next startup may retry
                                // (for example after a codec or Shell provider is installed).
                                upsert_pending.fetch_sub(1, Ordering::AcqRel);
                                continue;
                            };
                            match upsert_library.update_thumbnail_path(&path, Some(&thumbnail)) {
                                Ok(()) => upsert_dirty.store(true, Ordering::Release),
                                Err(error) => {
                                    warn!(%error, "failed to update cached video thumbnail")
                                }
                            }
                        }
                    }
                    upsert_pending.fetch_sub(1, Ordering::AcqRel);
                }
            })
        {
            error!(%error, "failed to start crystal-library-upsert worker");
        }

        Self {
            tx,
            upsert_tx,
            library_dirty,
            pending_upserts,
            pending_favorite_writes,
        }
    }

    pub(crate) fn enqueue_progress(&self, progress: PlaybackProgress) {
        if self.tx.send(LibraryIoJob::Progress(progress)).is_err() {
            warn!("library IO worker is not accepting progress writes");
        }
    }

    pub(crate) fn enqueue_session(&self, session: SessionQueue) {
        if self.tx.send(LibraryIoJob::Session(session)).is_err() {
            warn!("library IO worker is not accepting session writes");
        }
    }

    pub(crate) fn enqueue_upsert_paths(&self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.pending_upserts.fetch_add(1, Ordering::AcqRel);
        if self
            .upsert_tx
            .send(LibraryUpsertJob::Upsert(paths))
            .is_err()
        {
            self.pending_upserts.fetch_sub(1, Ordering::AcqRel);
            warn!("library IO worker is not accepting upsert jobs");
        }
    }

    /// Queues a background thumbnail refresh for one existing video row.
    pub(crate) fn enqueue_refresh_thumbnail(&self, path: PathBuf) {
        self.pending_upserts.fetch_add(1, Ordering::AcqRel);
        if self
            .upsert_tx
            .send(LibraryUpsertJob::RefreshThumbnail(path))
            .is_err()
        {
            self.pending_upserts.fetch_sub(1, Ordering::AcqRel);
            warn!("library IO worker is not accepting thumbnail refresh jobs");
        }
    }

    /// Whether slow-lane probe/upsert batches are still queued or running.
    pub(crate) fn has_pending_upserts(&self) -> bool {
        self.pending_upserts.load(Ordering::Acquire) > 0
    }

    /// Queues a favorite toggle on the fast lane (callers update their cache
    /// optimistically; dirty is set after the write so a concurrent cache
    /// reload cannot observe a pre-write DB snapshot as "fresh").
    pub(crate) fn enqueue_set_favorite(&self, media_id: i64, is_favorite: bool) {
        self.pending_favorite_writes.fetch_add(1, Ordering::AcqRel);
        if self
            .tx
            .send(LibraryIoJob::SetFavorite {
                media_id,
                is_favorite,
            })
            .is_err()
        {
            self.pending_favorite_writes.fetch_sub(1, Ordering::AcqRel);
            warn!("library IO worker is not accepting favorite writes");
        }
    }

    /// Queues deletion of one history row (callers update caches optimistically).
    pub(crate) fn enqueue_delete_history(&self, id: i64) {
        if self.tx.send(LibraryIoJob::DeleteHistory { id }).is_err() {
            warn!("library IO worker is not accepting history deletes");
        }
    }

    /// Queues clearing of the entire playback history.
    pub(crate) fn enqueue_clear_history(&self) {
        if self.tx.send(LibraryIoJob::ClearHistory).is_err() {
            warn!("library IO worker is not accepting clear-history");
        }
    }

    /// Queues removal of one library row for a missing local source path.
    pub(crate) fn enqueue_remove_media_by_path(&self, path: PathBuf) {
        if self.tx.send(LibraryIoJob::RemoveMediaByPath(path)).is_err() {
            warn!("library IO worker is not accepting missing-media deletions");
        }
    }

    /// Persists a user-captured PNG cover path for one existing row.
    pub(crate) fn enqueue_set_thumbnail(&self, path: PathBuf, thumbnail: PathBuf) {
        if self
            .tx
            .send(LibraryIoJob::SetThumbnail { path, thumbnail })
            .is_err()
        {
            warn!("library IO worker is not accepting captured cover writes");
        }
    }

    /// True while a favorite write is queued or executing.
    pub(crate) fn has_pending_favorite_writes(&self) -> bool {
        self.pending_favorite_writes.load(Ordering::Acquire) > 0
    }

    pub(crate) fn enqueue_load_caches(&self, reply: Sender<LibraryCacheSnapshot>) {
        if self.tx.send(LibraryIoJob::LoadCaches(reply)).is_err() {
            warn!("library IO worker is not accepting cache reads");
        }
    }

    /// Loads caches on the worker and blocks until the snapshot is ready.
    pub(crate) fn load_caches_and_wait(&self) -> LibraryCacheSnapshot {
        let (tx, rx) = mpsc::channel();
        self.enqueue_load_caches(tx);
        match rx.recv_timeout(IO_WAIT_TIMEOUT) {
            Ok(snapshot) => snapshot,
            Err(RecvTimeoutError::Timeout) => {
                warn!(
                    timeout = ?IO_WAIT_TIMEOUT,
                    "timed out waiting for library cache read; UI will start with empty caches"
                );
                LibraryCacheSnapshot {
                    message: Some(
                        "Library cache load timed out; lists may be empty until refresh.".into(),
                    ),
                    ..LibraryCacheSnapshot::default()
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                warn!("library IO worker closed before cache reply");
                LibraryCacheSnapshot {
                    message: Some("Library IO worker stopped before cache load finished.".into()),
                    ..LibraryCacheSnapshot::default()
                }
            }
        }
    }

    pub(crate) fn load_session_and_wait(&self) -> Result<SessionQueue, LibraryError> {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(LibraryIoJob::LoadSession(tx)).is_err() {
            return Err(LibraryError::Unavailable(
                "library IO worker is not accepting session reads".into(),
            ));
        }
        match rx.recv_timeout(IO_WAIT_TIMEOUT) {
            Ok(session) => session,
            Err(RecvTimeoutError::Timeout) => Err(LibraryError::Unavailable(
                "timed out waiting for session queue read".into(),
            )),
            Err(RecvTimeoutError::Disconnected) => Err(LibraryError::Unavailable(
                "library IO worker closed before session reply".into(),
            )),
        }
    }

    /// Returns true once when library/history/favorite caches need a refresh.
    pub(crate) fn take_cache_dirty(&self) -> bool {
        self.library_dirty.swap(false, Ordering::AcqRel)
    }

    /// Peeks the dirty flag without consuming it (used to keep the UI polling).
    pub(crate) fn has_pending_refresh(&self) -> bool {
        self.library_dirty.load(Ordering::Acquire)
    }

    /// Enqueues `progress` then waits until the worker has processed it (and
    /// any jobs queued before the barrier). Returns `false` when the wait
    /// timed out or the worker is unavailable.
    pub(crate) fn write_progress_and_wait(&self, progress: PlaybackProgress) -> bool {
        self.enqueue_progress(progress);
        self.wait_barrier()
    }

    /// Like [`Self::write_progress_and_wait`], but with a short timeout for
    /// pause / stop so a hung worker cannot freeze the UI for 10 seconds.
    pub(crate) fn write_progress_and_wait_brief(&self, progress: PlaybackProgress) -> bool {
        self.enqueue_progress(progress);
        self.wait_barrier_timeout(IO_BRIEF_WAIT_TIMEOUT)
    }

    /// Enqueues `session` then waits for the fast-lane barrier. Returns `false`
    /// when the wait timed out or the worker is unavailable.
    pub(crate) fn write_session_and_wait(&self, session: SessionQueue) -> bool {
        self.enqueue_session(session);
        self.wait_barrier()
    }

    /// Waits until previously queued fast-lane jobs finish (full Drop timeout).
    pub(crate) fn wait_barrier(&self) -> bool {
        self.wait_barrier_timeout(IO_WAIT_TIMEOUT)
    }

    fn wait_barrier_timeout(&self, timeout: Duration) -> bool {
        let (done_tx, done_rx) = mpsc::channel();
        if self.tx.send(LibraryIoJob::Barrier(done_tx)).is_err() {
            warn!("library IO worker is not accepting barriers");
            return false;
        }
        match done_rx.recv_timeout(timeout) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => {
                // Drop / startup callers continue so the UI never hangs forever;
                // in-memory resume_positions still hold the latest values.
                tracing::error!(
                    ?timeout,
                    "timed out waiting for library IO barrier; continuing without flush confirmation"
                );
                false
            }
            Err(RecvTimeoutError::Disconnected) => {
                tracing::error!("library IO worker closed before barrier reply");
                false
            }
        }
    }
}

fn load_cache_snapshot(library: &dyn MediaLibrary) -> LibraryCacheSnapshot {
    let mut message = None;
    let library_rows = match library.list_library() {
        Ok(items) => items,
        Err(error) => {
            warn!(%error, "failed to load media library");
            message = Some(format!("Library read failed: {error}"));
            Vec::new()
        }
    };
    let history = match library.list_history() {
        Ok(entries) => entries,
        Err(error) => {
            warn!(%error, "failed to load playback history");
            if message.is_none() {
                message = Some(format!("History read failed: {error}"));
            }
            Vec::new()
        }
    };
    let favorite_ids = match library.list_favorites() {
        Ok(items) => items.into_iter().map(|item| item.id).collect(),
        Err(error) => {
            warn!(%error, "failed to load favorites");
            if message.is_none() {
                message = Some(format!("Favorites read failed: {error}"));
            }
            HashSet::new()
        }
    };
    let resume_positions = match library.list_resume_positions() {
        Ok(positions) => positions.into_iter().collect(),
        Err(error) => {
            warn!(%error, "failed to load resume positions");
            if message.is_none() {
                message = Some(format!("Resume positions read failed: {error}"));
            }
            HashMap::new()
        }
    };
    LibraryCacheSnapshot {
        library: library_rows,
        history,
        favorite_ids,
        resume_positions,
        message,
    }
}

#[cfg(test)]
mod tests;
