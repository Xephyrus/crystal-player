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
            lane: None,
        }],
        current_index: Some(0),
    });
    io.write_session_and_wait(SessionQueue {
        entries: vec![
            SessionQueueEntry {
                source: MediaSource::File(PathBuf::from("F:/music/b.wav")),
                title: "B".into(),
                lane: None,
            },
            SessionQueueEntry {
                source: MediaSource::Url("https://example.com/c.mp3".into()),
                title: "C".into(),
                lane: None,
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

#[test]
fn should_mark_cache_dirty_after_progress_and_favorite_jobs() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: PathBuf::from("F:/music/dirty.wav"),
            title: "Dirty".into(),
            artist: None,
            album: None,
            duration: Some(Duration::from_secs(30)),
            thumbnail: None,
            file_size_bytes: Some(1),
            mtime_ms: Some(1),
        }])
        .expect("seed");
    let id = library.list_library().expect("list")[0].id;
    let io = LibraryIoQueue::start(library.clone());
    assert!(!io.take_cache_dirty());

    io.enqueue_progress(PlaybackProgress {
        source_path: PathBuf::from("F:/music/dirty.wav"),
        title: "Dirty".into(),
        position: Duration::from_secs(12),
        duration: Some(Duration::from_secs(30)),
    });
    io.wait_barrier();
    assert!(io.take_cache_dirty(), "progress writes should dirty caches");
    assert!(!io.take_cache_dirty(), "dirty flag should be consumed once");

    io.enqueue_set_favorite(id, true);
    // Do not assert `has_pending_favorite_writes` before the barrier: the worker
    // can finish (and clear the counter) before this thread observes it.
    io.wait_barrier();
    assert!(
        !io.has_pending_favorite_writes(),
        "pending favorite count should clear after the write"
    );
    assert!(io.take_cache_dirty(), "favorite writes should dirty caches");
    assert_eq!(library.list_favorites().expect("favorites").len(), 1);
}
