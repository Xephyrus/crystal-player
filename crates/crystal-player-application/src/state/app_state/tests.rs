use super::*;
use crate::state::library_io::LibraryCacheSnapshot;
use crystal_player_common::absolute_library_path;
use crystal_player_domain::{PlaybackState, ScannedMedia};
use crystal_player_engine::{EngineError, MediaEngine, MockEngine};
use crystal_player_infrastructure::{
    FsLocalMediaMetadata, FsMediaScanner, repositories::SqliteMediaLibrary,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::thread;
use std::time::Duration;
use std::time::Instant;

mod open_paths;
mod playback;
mod session;

fn test_state() -> AppState {
    AppState::with_engine(Box::new(MockEngine::new()))
}

fn with_fs_library(engine: Box<dyn MediaEngine>, library: Arc<dyn MediaLibrary>) -> AppState {
    AppState::with_engine_and_library_ports(
        engine,
        library,
        Arc::new(FsMediaScanner),
        Arc::new(FsLocalMediaMetadata),
    )
}

/// Opens the workspace demo plus a temp copy so tests get a two-item queue.
fn open_two_demo_tracks(state: &mut AppState) -> PathBuf {
    let demo = resolve_demo_media_path().expect("demo path");
    // Unique per call so parallel tests do not delete each other's copies.
    let dir = std::env::temp_dir().join(format!(
        "crystal-player-two-tracks-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let ext = demo.extension().and_then(|e| e.to_str()).unwrap_or("wav");
    let second = dir.join(format!("second.{ext}"));
    fs::copy(&demo, &second).expect("copy demo");
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![demo, second]))
        .expect("open two tracks");
    dir
}

/// Test double whose `load` always fails; other methods delegate to Mock.
struct FailingLoadEngine {
    inner: MockEngine,
}

impl FailingLoadEngine {
    fn always_fail() -> Self {
        Self {
            inner: MockEngine::new(),
        }
    }
}

impl MediaEngine for FailingLoadEngine {
    fn load(&mut self, _source: &MediaSource) -> Result<(), EngineError> {
        Err(EngineError::LoadFailed("forced load failure".into()))
    }

    fn play(&mut self) -> Result<(), EngineError> {
        self.inner.play()
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        self.inner.pause()
    }

    fn stop(&mut self) -> Result<(), EngineError> {
        self.inner.stop()
    }

    fn clear_media(&mut self) -> Result<(), EngineError> {
        self.inner.clear_media()
    }

    fn seek(&mut self, position: Duration) -> Result<(), EngineError> {
        self.inner.seek(position)
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), EngineError> {
        self.inner.set_volume(volume)
    }

    fn set_speed(&mut self, speed: f64) -> Result<(), EngineError> {
        self.inner.set_speed(speed)
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), EngineError> {
        self.inner.set_muted(muted)
    }

    fn get_position(&self) -> Duration {
        self.inner.get_position()
    }

    fn get_duration(&self) -> Option<Duration> {
        self.inner.get_duration()
    }

    fn get_state(&self) -> PlaybackState {
        self.inner.get_state()
    }

    fn get_volume(&self) -> f32 {
        self.inner.get_volume()
    }

    fn get_speed(&self) -> f64 {
        self.inner.get_speed()
    }

    fn is_muted(&self) -> bool {
        self.inner.is_muted()
    }

    fn current_media(&self) -> Option<MediaItem> {
        self.inner.current_media()
    }

    fn poll(&mut self) {
        self.inner.poll();
    }
}

#[test]
fn should_report_library_unavailable_without_a_store() {
    let mut state = test_state();
    let error = state
        .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::DemoFolder))
        .expect_err("no library configured");
    assert!(matches!(error, PlaybackCommandError::Library(_)));
}

#[test]
fn should_refuse_filesystem_root_scans() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = with_fs_library(Box::new(MockEngine::new()), library);
    #[cfg(windows)]
    let root = PathBuf::from(r"C:\");
    #[cfg(not(windows))]
    let root = PathBuf::from("/");
    let error = state
        .dispatch_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(root)))
        .expect_err("drive root must be rejected");
    assert!(matches!(error, PlaybackCommandError::Library(_)));
    assert!(
        state
            .playback_snapshot()
            .library_message
            .as_deref()
            .is_some_and(|message| message.contains("根目录")),
        "expected library_message for rejected root"
    );
}

#[test]
fn should_remove_library_item_manually_without_deleting_file() {
    let dir = temp_test_dir("manual-library-remove");
    let path = dir.join("keep-me.wav");
    fs::write(&path, b"temporary audio").expect("write temp audio");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: path.clone(),
            title: "Keep Me".into(),
            artist: None,
            album: None,
            duration: Some(Duration::from_secs(4)),
            thumbnail: None,
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");
    let mut state = with_fs_library(Box::new(MockEngine::new()), library.clone());
    let id = state.playback_snapshot().library[0].id;
    state
        .execute_playback(PlaybackCommand::RemoveLibraryItem(id))
        .expect("remove library item");
    assert!(state.playback_snapshot().library.is_empty());
    assert!(
        path.is_file(),
        "manual removal must never delete the source file"
    );
    assert!(
        state
            .status_message()
            .is_some_and(|message| message.contains("原文件仍然保留"))
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    while !library.list_library().expect("read library").is_empty() {
        assert!(Instant::now() < deadline, "DB row was not removed");
        thread::sleep(Duration::from_millis(10));
    }
    let _ = fs::remove_dir_all(&dir);
}

fn temp_test_dir(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("crystal-player-app-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn wait_for_scan(state: &mut AppState) -> PlaybackSnapshot {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snapshot = state.playback_snapshot();
        if !snapshot.is_scanning {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "scan did not complete in time: {snapshot:?}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn should_skip_prune_when_inventory_is_incomplete() {
    let mut prune_called = false;
    let skipped = resolve_prune_count(false, || {
        prune_called = true;
        Ok(99)
    })
    .expect("incomplete inventory should not error");
    assert_eq!(skipped, 0);
    assert!(!prune_called);

    let pruned = resolve_prune_count(true, || Ok(2)).expect("complete inventory");
    assert_eq!(pruned, 2);

    // Incomplete walk must not delete rows that were simply not enumerated.
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .upsert_scanned_media(&[
            ScannedMedia {
                source_path: PathBuf::from("F:/music/visible.wav"),
                title: "Visible".into(),
                artist: None,
                album: None,
                duration: Some(Duration::from_secs(10)),
                thumbnail: None,
                file_size_bytes: Some(100),
                mtime_ms: Some(1),
            },
            ScannedMedia {
                source_path: PathBuf::from("F:/music/hidden.wav"),
                title: "Hidden".into(),
                artist: None,
                album: None,
                duration: Some(Duration::from_secs(10)),
                thumbnail: None,
                file_size_bytes: Some(100),
                mtime_ms: Some(1),
            },
        ])
        .expect("seed");
    let guarded = resolve_prune_count(false, || {
        library.prune_missing_under(
            Path::new("F:/music"),
            &[PathBuf::from("F:/music/visible.wav")],
        )
    })
    .expect("guarded prune");
    assert_eq!(guarded, 0);
    assert_eq!(library.list_library().expect("list").len(), 2);
}

#[test]
fn should_scan_folder_in_background_and_show_library_in_snapshot() {
    let dir = temp_test_dir("scan-flow");
    let album = dir.join("album");
    fs::create_dir_all(&album).expect("create album folder");
    // Prefer the committed WAV fixture — preferred demo may be an MP3 whose
    // bytes must not be written under a `.wav` extension (lofty would skip).
    let sample = fs::read(
        crystal_player_common::resolve_demo_media_fallback_path()
            .or_else(resolve_demo_media_path)
            .expect("resolve demo WAV"),
    )
    .expect("read demo WAV fixture");
    fs::write(album.join("Scan Song.wav"), sample).expect("write audio fixture");
    fs::write(dir.join("readme.txt"), b"not audio").expect("write non-audio fixture");

    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = with_fs_library(Box::new(MockEngine::new()), library);
    state
        .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
            dir.clone(),
        )))
        .expect("start scan");
    assert!(state.playback_snapshot().is_scanning);

    let snapshot = wait_for_scan(&mut state);
    assert_eq!(snapshot.library.len(), 1, "{snapshot:?}");
    assert_eq!(snapshot.library[0].title, "Scan Song");
    assert!(snapshot.library[0].subtitle.is_empty());
    assert!(!snapshot.library[0].is_video);
    assert!(
        snapshot.library_message.as_deref().is_some_and(|message| {
            message.starts_with("已扫描 1 个文件：导入/更新 1，未变 0，跳过 0，清理 0")
        }),
        "unexpected scan message: {:?}",
        snapshot.library_message
    );

    // Rescan without changes: skip probe via fingerprints, prune nothing.
    state
        .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
            dir.clone(),
        )))
        .expect("start rescan");
    let rescan = wait_for_scan(&mut state);
    assert_eq!(rescan.library.len(), 1);
    assert!(
        rescan.library_message.as_deref().is_some_and(|message| {
            message.contains("导入/更新 0")
                && message.contains("未变 1")
                && message.contains("清理 0")
        }),
        "unexpected rescan message: {:?}",
        rescan.library_message
    );

    // Delete the on-disk file and rescan: prune the stale library row.
    fs::remove_file(album.join("Scan Song.wav")).expect("delete scanned file");
    state
        .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
            dir.clone(),
        )))
        .expect("start prune scan");
    let pruned = wait_for_scan(&mut state);
    assert!(pruned.library.is_empty(), "{pruned:?}");
    assert!(
        pruned.library_message.as_deref().is_some_and(|message| {
            message.contains("导入/更新 0") && message.contains("清理 1")
        }),
        "unexpected prune message: {:?}",
        pruned.library_message
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_publish_scan_progress_and_handle_cancelled_completion() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = with_fs_library(Box::new(MockEngine::new()), library);
    let (sender, receiver) = std::sync::mpsc::channel();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let shared = Arc::new(std::sync::Mutex::new(ScanProgressView {
        phase: ScanPhaseView::Probing,
        candidates: 10,
        processed: 4,
        current_path: Some("F:/music/song.wav".into()),
    }));
    state.scan_receiver = Some(receiver);
    state.scan_cancel = Some(cancel.clone());
    state.scan_progress_shared = Some(shared);
    state.scan_progress = Some(ScanProgressView::default());

    let running = state.playback_snapshot();
    assert!(running.is_scanning);
    let progress = running.scan_progress.expect("progress snapshot");
    assert_eq!(progress.phase, ScanPhaseView::Probing);
    assert_eq!((progress.processed, progress.candidates), (4, 10));

    state
        .execute_playback(PlaybackCommand::CancelLibraryScan)
        .expect("request cancel");
    assert!(
        cancel.load(std::sync::atomic::Ordering::Acquire),
        "cancel command must signal the worker flag"
    );
    assert!(
        state
            .library_message
            .as_deref()
            .is_some_and(|message| message.contains("取消扫描"))
    );

    sender
        .send(Ok(ScanCompletion {
            library: None,
            message: "已取消扫描。".into(),
        }))
        .expect("send cancel completion");
    let finished = state.playback_snapshot();
    assert!(!finished.is_scanning);
    assert!(finished.scan_progress.is_none());
    assert_eq!(finished.library_message.as_deref(), Some("已取消扫描。"));
    assert!(finished.library.is_empty(), "cancelled scans keep old rows");
}

#[test]
fn should_scan_video_files_into_video_library_rows() {
    let dir = temp_test_dir("video-scan-flow");
    fs::create_dir_all(&dir).expect("create temp dir");
    fs::write(dir.join("Clip.mp4"), b"placeholder video bytes").expect("write video fixture");
    fs::write(dir.join("Clip.jpg"), b"sidecar cover").expect("write cover fixture");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = with_fs_library(Box::new(MockEngine::new()), library);
    state
        .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
            dir.clone(),
        )))
        .expect("start video scan");
    let snapshot = wait_for_scan(&mut state);
    assert_eq!(snapshot.library.len(), 1);
    assert_eq!(snapshot.library[0].title, "Clip");
    assert!(snapshot.library[0].is_video);
    assert!(snapshot.library[0].duration_secs.is_none());
    assert!(snapshot.library[0].thumbnail.is_some());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_persist_progress_and_resume_library_item_and_history_entry() {
    let dir = temp_test_dir("resume-library");
    let source = dir.join("song.wav");
    fs::write(&source, b"temporary audio").expect("write temp audio");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: source.clone(),
            title: "Song Title".into(),
            artist: Some("Singer".into()),
            album: Some("Album".into()),
            duration: Some(Duration::from_secs(180)),
            thumbnail: None,
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");

    let mut state = with_fs_library(Box::new(MockEngine::new()), library.clone());
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.library.len(), 1);
    assert_eq!(snapshot.library[0].title, "Song Title");
    assert_eq!(snapshot.library[0].subtitle, "Singer · Album");
    let id = snapshot.library[0].id;

    state
        .execute_playback(PlaybackCommand::PlayLibraryItem(id))
        .expect("play library item");
    let playing = state.playback_snapshot();
    assert_eq!(playing.state, PlaybackState::Playing);
    // Chrome titles prefer the file name (with extension). Library paths are
    // normalized to lowercase on Windows, so the casing follows the stored path.
    assert_eq!(playing.title(), "song.wav");
    assert_eq!(
        playing.current_media.as_ref().map(|m| m.title.as_str()),
        Some("Song Title"),
        "tagged library title still overlays MediaItem metadata"
    );
    assert!(playing.position < Duration::from_secs(1));

    state
        .execute_playback(PlaybackCommand::ClearQueue)
        .expect("clear queue");
    assert_eq!(
        state.playback_snapshot().title(),
        "song.wav",
        "display title keeps the file name after ClearQueue"
    );
    assert_eq!(
        state
            .playback_snapshot()
            .current_media
            .as_ref()
            .map(|m| m.title.as_str()),
        Some("Song Title"),
        "metadata overlay should survive ClearQueue"
    );

    state
        .execute_playback(PlaybackCommand::Seek(Duration::from_secs(42)))
        .expect("seek");
    state
        .execute_playback(PlaybackCommand::TogglePlayPause)
        .expect("pause");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snapshot = state.playback_snapshot();
        if snapshot.history.len() == 1 && !snapshot.is_refreshing {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "history cache did not refresh after pause: {snapshot:?}"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let history = library.list_history().expect("history");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].title, "Song Title");
    assert!(history[0].position >= Duration::from_secs(42));
    assert!(history[0].position < Duration::from_secs(43));
    let history_id = history[0].id;
    drop(state);

    let mut resumed = with_fs_library(Box::new(MockEngine::new()), library.clone());
    let snapshot = resumed.playback_snapshot();
    assert_eq!(snapshot.history.len(), 1);
    assert_eq!(snapshot.history[0].id, history_id);
    resumed
        .execute_playback(PlaybackCommand::PlayLibraryItem(id))
        .expect("resume library item");
    let resumed_snapshot = resumed.playback_snapshot();
    assert_eq!(resumed_snapshot.state, PlaybackState::Playing);
    assert!(
        resumed_snapshot.position >= Duration::from_secs(42),
        "expected resume near 42s, got {:?}",
        resumed_snapshot.position
    );
    assert!(resumed_snapshot.position < Duration::from_secs(44));

    let mut from_history = with_fs_library(Box::new(MockEngine::new()), library.clone());
    from_history
        .execute_playback(PlaybackCommand::PlayHistoryItem(history_id))
        .expect("play history entry");
    let from_history_snapshot = from_history.playback_snapshot();
    assert_eq!(from_history_snapshot.state, PlaybackState::Playing);
    // Local files prefer the on-disk name (with extension) for chrome titles.
    assert_eq!(from_history_snapshot.title(), "song.wav");
    assert!(from_history_snapshot.position >= Duration::from_secs(42));
    let _ = fs::remove_dir_all(&dir);
}
