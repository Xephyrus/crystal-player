//! Serial library IO queue so async writes cannot race past sync flushes,
//! and cache reads stay off the UI thread.

use crystal_player_domain::{
    LibraryError, LibraryMedia, MediaLibrary, PlaybackHistoryEntry, PlaybackProgress, ScannedMedia,
    SessionQueue,
};
use crystal_player_infrastructure::probe_local_audio;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use tracing::warn;

/// Snapshot of library/history/favorites lists loaded on the IO worker.
#[derive(Debug, Default, Clone)]
pub(crate) struct LibraryCacheSnapshot {
    pub library: Vec<LibraryMedia>,
    pub history: Vec<PlaybackHistoryEntry>,
    pub favorite_ids: HashSet<i64>,
    pub message: Option<String>,
}

enum LibraryIoJob {
    Progress(PlaybackProgress),
    Session(SessionQueue),
    /// Probe local paths then upsert into the media library.
    UpsertPaths(Vec<PathBuf>),
    /// Load library / history / favorites lists for UI caches.
    LoadCaches(Sender<LibraryCacheSnapshot>),
    /// Read a resume position for one source key.
    ResumePosition {
        source_path: PathBuf,
        reply: Sender<Result<Option<Duration>, LibraryError>>,
    },
    /// Load the persisted session queue.
    LoadSession(Sender<Result<SessionQueue, LibraryError>>),
    /// Blocks the caller until previously queued jobs have finished.
    Barrier(Sender<()>),
}

/// Single-threaded worker for progress, session, upserts, and cache reads.
///
/// All jobs run in order on one worker. Sync paths enqueue then wait on a
/// barrier so in-flight older snapshots cannot overwrite a newer flush.
#[derive(Debug)]
pub(crate) struct LibraryIoQueue {
    tx: Sender<LibraryIoJob>,
    library_dirty: Arc<AtomicBool>,
}

impl LibraryIoQueue {
    pub(crate) fn start(library: Arc<dyn MediaLibrary>) -> Self {
        let (tx, rx) = mpsc::channel::<LibraryIoJob>();
        let library_dirty = Arc::new(AtomicBool::new(false));
        let dirty = Arc::clone(&library_dirty);
        let _ = std::thread::Builder::new()
            .name("crystal-library-io".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    match job {
                        LibraryIoJob::Progress(progress) => {
                            if let Err(error) = library.record_progress(&progress) {
                                warn!(%error, "failed to save playback progress");
                            }
                        }
                        LibraryIoJob::Session(session) => {
                            if let Err(error) = library.save_session_queue(&session) {
                                warn!(%error, "failed to save session queue");
                            }
                        }
                        LibraryIoJob::UpsertPaths(paths) => {
                            let items: Vec<ScannedMedia> = paths
                                .iter()
                                .filter_map(|path| probe_local_audio(path))
                                .collect();
                            if items.is_empty() {
                                continue;
                            }
                            match library.upsert_scanned_media(&items) {
                                Ok(_) => dirty.store(true, Ordering::Release),
                                Err(error) => {
                                    warn!(%error, "failed to upsert opened media into library")
                                }
                            }
                        }
                        LibraryIoJob::LoadCaches(reply) => {
                            let _ = reply.send(load_cache_snapshot(library.as_ref()));
                        }
                        LibraryIoJob::ResumePosition { source_path, reply } => {
                            let _ = reply.send(library.resume_position(&source_path));
                        }
                        LibraryIoJob::LoadSession(reply) => {
                            let _ = reply.send(library.load_session_queue());
                        }
                        LibraryIoJob::Barrier(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            });
        Self { tx, library_dirty }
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
        if self.tx.send(LibraryIoJob::UpsertPaths(paths)).is_err() {
            warn!("library IO worker is not accepting upsert jobs");
        }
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
        rx.recv().unwrap_or_default()
    }

    pub(crate) fn resume_position_and_wait(
        &self,
        source_path: PathBuf,
    ) -> Result<Option<Duration>, LibraryError> {
        let (tx, rx) = mpsc::channel();
        if self
            .tx
            .send(LibraryIoJob::ResumePosition {
                source_path,
                reply: tx,
            })
            .is_err()
        {
            return Err(LibraryError::Unavailable(
                "library IO worker is not accepting resume reads".into(),
            ));
        }
        rx.recv().unwrap_or_else(|_| {
            Err(LibraryError::Unavailable(
                "library IO worker closed before resume reply".into(),
            ))
        })
    }

    pub(crate) fn load_session_and_wait(&self) -> Result<SessionQueue, LibraryError> {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(LibraryIoJob::LoadSession(tx)).is_err() {
            return Err(LibraryError::Unavailable(
                "library IO worker is not accepting session reads".into(),
            ));
        }
        rx.recv().unwrap_or_else(|_| {
            Err(LibraryError::Unavailable(
                "library IO worker closed before session reply".into(),
            ))
        })
    }

    /// Returns true once when the library was mutated by a background upsert.
    pub(crate) fn take_library_dirty(&self) -> bool {
        self.library_dirty.swap(false, Ordering::AcqRel)
    }

    /// Enqueues `progress` then waits until the worker has processed it (and
    /// any jobs queued before the barrier).
    pub(crate) fn write_progress_and_wait(&self, progress: PlaybackProgress) {
        self.enqueue_progress(progress);
        self.wait_barrier();
    }

    pub(crate) fn write_session_and_wait(&self, session: SessionQueue) {
        self.enqueue_session(session);
        self.wait_barrier();
    }

    pub(crate) fn wait_barrier(&self) {
        let (done_tx, done_rx) = mpsc::channel();
        if self.tx.send(LibraryIoJob::Barrier(done_tx)).is_err() {
            warn!("library IO worker is not accepting barriers");
            return;
        }
        let _ = done_rx.recv();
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
    LibraryCacheSnapshot {
        library: library_rows,
        history,
        favorite_ids,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crystal_player_domain::SessionQueueEntry;
    use crystal_player_domain::{MediaSource, SessionQueue};
    use crystal_player_infrastructure::repositories::SqliteMediaLibrary;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    #[test]
    fn should_flush_async_session_before_sync_barrier_returns() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("library"));
        let io = LibraryIoQueue::start(library.clone());

        io.enqueue_session(SessionQueue {
            entries: vec![SessionQueueEntry {
                source: MediaSource::Url("https://example.com/a.mp3".into()),
                title: "A".into(),
            }],
            current_index: Some(0),
        });
        io.write_session_and_wait(SessionQueue {
            entries: vec![
                SessionQueueEntry {
                    source: MediaSource::File(PathBuf::from("F:/music/b.wav")),
                    title: "B".into(),
                },
                SessionQueueEntry {
                    source: MediaSource::Url("https://example.com/c.mp3".into()),
                    title: "C".into(),
                },
            ],
            current_index: Some(1),
        });

        let loaded = library.load_session_queue().expect("load");
        assert_eq!(loaded.entries.len(), 2);
        assert_eq!(loaded.current_index, Some(1));
        assert_eq!(loaded.entries[0].title, "B");
        assert_eq!(loaded.entries[1].title, "C");
    }

    #[test]
    fn should_flush_progress_through_serial_queue() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("library"));
        let io = LibraryIoQueue::start(library.clone());
        io.enqueue_progress(PlaybackProgress {
            source_path: PathBuf::from("https://example.com/a.mp3"),
            title: "A".into(),
            position: Duration::from_secs(3),
            duration: Some(Duration::from_secs(30)),
        });
        io.write_progress_and_wait(PlaybackProgress {
            source_path: PathBuf::from("https://example.com/a.mp3"),
            title: "A".into(),
            position: Duration::from_secs(12),
            duration: Some(Duration::from_secs(30)),
        });
        assert_eq!(
            library
                .resume_position(Path::new("https://example.com/a.mp3"))
                .expect("resume"),
            Some(Duration::from_secs(12))
        );
    }

    #[test]
    fn should_load_caches_on_worker_thread() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("library"));
        library
            .upsert_scanned_media(&[ScannedMedia {
                source_path: PathBuf::from("F:/music/a.wav"),
                title: "A".into(),
                artist: None,
                album: None,
                duration: Some(Duration::from_secs(10)),
                thumbnail: None,
                file_size_bytes: Some(1),
                mtime_ms: Some(1),
            }])
            .expect("upsert");
        let io = LibraryIoQueue::start(library);
        let snapshot = io.load_caches_and_wait();
        assert_eq!(snapshot.library.len(), 1);
        assert_eq!(snapshot.library[0].title, "A");
        assert!(snapshot.message.is_none());
    }
}
