use super::*;
use crate::state::library_io::LibraryCacheSnapshot;
use crystal_player_domain::{PlaybackState, ScannedMedia};
use crystal_player_engine::{EngineError, MediaEngine, MockEngine};
use crystal_player_infrastructure::absolute_library_path;
use crystal_player_infrastructure::repositories::SqliteMediaLibrary;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use std::time::Instant;

fn test_state() -> AppState {
    AppState::with_engine(Box::new(MockEngine::new()))
}

#[derive(Default)]
struct DeferredLoadState {
    pending: Option<MediaSource>,
    ready: Option<(MediaSource, bool)>,
    requests: Vec<MediaSource>,
}

/// Test engine whose begin_load stays pending until the test completes it.
struct DeferredLoadEngine {
    inner: MockEngine,
    state: Arc<Mutex<DeferredLoadState>>,
}

impl DeferredLoadEngine {
    fn new() -> (Self, Arc<Mutex<DeferredLoadState>>) {
        let state = Arc::new(Mutex::new(DeferredLoadState::default()));
        (
            Self {
                inner: MockEngine::new(),
                state: Arc::clone(&state),
            },
            state,
        )
    }
}

fn complete_deferred_load(state: &Arc<Mutex<DeferredLoadState>>, ok: bool) {
    let mut state = state.lock().expect("deferred load state");
    let source = state.pending.take().expect("pending deferred load");
    state.ready = Some((source, ok));
}

impl MediaEngine for DeferredLoadEngine {
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        self.inner.load(source)
    }

    fn begin_load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        let mut state = self.state.lock().expect("deferred load state");
        assert!(state.pending.is_none(), "deferred load already pending");
        state.pending = Some(source.clone());
        state.requests.push(source.clone());
        Ok(())
    }

    fn poll_load(&mut self) -> Option<Result<(), EngineError>> {
        let ready = self.state.lock().expect("deferred load state").ready.take();
        let (source, ok) = ready?;
        if ok {
            Some(self.inner.load(&source))
        } else {
            Some(Err(EngineError::LoadFailed(
                "deferred test load failure".into(),
            )))
        }
    }

    fn has_pending_load(&self) -> bool {
        let state = self.state.lock().expect("deferred load state");
        state.pending.is_some() || state.ready.is_some()
    }

    fn cancel_load(&mut self) {
        let mut state = self.state.lock().expect("deferred load state");
        if let Some(source) = state.pending.take() {
            state.ready = Some((source, false));
        }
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

    fn take_runtime_error(&mut self) -> Option<String> {
        self.inner.take_runtime_error()
    }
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
    let second = dir.join("second.wav");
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
fn should_load_demo_and_navigate_to_player() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");

    assert_eq!(state.current_section(), NavigationSection::Player);

    let snapshot = state.playback_snapshot();
    assert!(snapshot.current_media.is_some());
    assert_eq!(snapshot.state, PlaybackState::Paused);
    assert_eq!(snapshot.duration, Some(Duration::from_secs(180)));
    assert_eq!(snapshot.queue.len(), 1);
    assert!(snapshot.queue[0].is_current);
    assert!(
        snapshot
            .current_media
            .as_ref()
            .and_then(|media| media.thumbnail.as_ref())
            .is_none(),
        "LoadDemo leaves cover to the shell background resolver"
    );
}

#[test]
fn should_reject_toggle_without_media_and_record_status() {
    let mut state = test_state();
    let error = state
        .dispatch_playback(PlaybackCommand::TogglePlayPause)
        .expect_err("toggle without media");

    assert_eq!(error, PlaybackCommandError::NoMedia);
    assert_eq!(state.status_message(), Some("no media is loaded"));
}

#[test]
fn should_toggle_play_pause_after_load() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    state
        .execute_playback(PlaybackCommand::TogglePlayPause)
        .expect("play");
    assert!(state.playback_snapshot().is_playing());

    state
        .execute_playback(PlaybackCommand::TogglePlayPause)
        .expect("pause");
    assert_eq!(state.playback_snapshot().state, PlaybackState::Paused);
}

#[test]
fn should_clear_status_message_after_successful_command() {
    let mut state = test_state();
    let _ = state.dispatch_playback(PlaybackCommand::TogglePlayPause);
    assert!(state.status_message().is_some());

    state
        .dispatch_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    assert!(state.status_message().is_none());
}

#[test]
fn should_seek_and_adjust_volume() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    state
        .execute_playback(PlaybackCommand::Seek(Duration::from_secs(30)))
        .expect("seek");
    assert_eq!(state.playback_snapshot().position, Duration::from_secs(30));

    state
        .execute_playback(PlaybackCommand::SeekBy(-10))
        .expect("seek by");
    assert_eq!(state.playback_snapshot().position, Duration::from_secs(20));

    state
        .execute_playback(PlaybackCommand::SetVolume(0.5))
        .expect("volume");
    state
        .execute_playback(PlaybackCommand::AdjustVolume(0.2))
        .expect("adjust volume");
    assert!((state.playback_snapshot().volume - 0.7).abs() < f32::EPSILON);

    state
        .execute_playback(PlaybackCommand::ToggleMute)
        .expect("mute");
    assert!(state.playback_snapshot().is_muted);
}

#[test]
fn should_navigate_queue_next_and_previous() {
    let demo = resolve_demo_media_path().expect("demo path");
    let dir = std::env::temp_dir().join("crystal-player-queue-nav");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let second = dir.join("second.wav");
    fs::copy(&demo, &second).expect("copy demo");

    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![demo, second]))
        .expect("open two tracks");
    assert_eq!(state.playback_snapshot().queue.len(), 2);
    assert!(!state.playback_snapshot().has_previous);
    assert!(state.playback_snapshot().has_next);

    state
        .execute_playback(PlaybackCommand::PlayNext)
        .expect("next");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.iter().filter(|e| e.is_current).count(), 1);
    assert!(snapshot.queue[1].is_current);
    assert!(snapshot.has_previous);

    state
        .execute_playback(PlaybackCommand::PlayPrevious)
        .expect("previous");
    assert!(state.playback_snapshot().queue[0].is_current);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_not_duplicate_demo_in_queue_on_reload() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo again");
    assert_eq!(
        state.playback_snapshot().queue.len(),
        1,
        "Load Demo must reuse the existing demo queue row"
    );
    assert_eq!(state.playback_snapshot().state, PlaybackState::Playing);
}

#[test]
fn should_clear_queue_without_stopping_engine() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    state
        .execute_playback(PlaybackCommand::TogglePlayPause)
        .expect("play");
    assert!(state.playback_snapshot().is_playing());
    // Simulate shell finishing background cover resolve before ClearQueue.
    state.set_playing_thumbnail(Some(PathBuf::from("F:/covers/demo.png")));

    state
        .execute_playback(PlaybackCommand::ClearQueue)
        .expect("clear queue");

    let snapshot = state.playback_snapshot();
    assert!(snapshot.queue.is_empty());
    assert!(snapshot.current_media.is_some());
    assert!(snapshot.is_playing());
    assert_eq!(
        snapshot
            .current_media
            .as_ref()
            .and_then(|media| media.thumbnail.as_ref()),
        Some(&PathBuf::from("F:/covers/demo.png")),
        "clearing the queue should keep the sticky playing cover"
    );
}

#[test]
fn should_auto_advance_only_after_successful_load() {
    let mut state = test_state();
    let dir = open_two_demo_tracks(&mut state);
    // PlayQueueIndex already load+plays.
    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("select first");
    assert!(state.playback_snapshot().is_playing());

    let duration = state.engine_duration().expect("duration");
    state
        .execute_playback(PlaybackCommand::Seek(duration))
        .expect("seek to end while playing");
    state.poll_engine();
    assert_eq!(state.engine.get_state(), PlaybackState::Ended);
    assert_eq!(state.queue.current_index(), Some(0));

    let snapshot = state.playback_snapshot();
    assert!(
        snapshot.queue[1].is_current,
        "auto-advance should commit the next queue index after load"
    );
    assert!(snapshot.is_playing());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_not_mutate_queue_when_reading_engine_duration() {
    let mut state = test_state();
    let dir = open_two_demo_tracks(&mut state);
    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("select first");
    assert!(state.playback_snapshot().is_playing());

    let duration = state.engine_duration().expect("duration");
    state
        .execute_playback(PlaybackCommand::Seek(duration))
        .expect("seek end");
    state.poll_engine();
    assert_eq!(state.engine.get_state(), PlaybackState::Ended);
    assert_eq!(state.queue.current_index(), Some(0));

    let _ = state.engine_duration();
    assert_eq!(
        state.queue.current_index(),
        Some(0),
        "engine_duration must not auto-advance the queue"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_keep_queue_index_when_adjacent_load_fails() {
    let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
    let path = resolve_demo_media_path().expect("demo path");
    state.queue.push(MediaItem::from_file_path(&path), true);
    state.queue.push(MediaItem::from_file_path(&path), false);
    assert_eq!(state.queue.current_index(), Some(0));

    let error = state
        .dispatch_playback(PlaybackCommand::PlayNext)
        .expect_err("next load should fail");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));
    assert_eq!(
        state.queue.current_index(),
        Some(0),
        "failed PlayNext must not advance the queue"
    );
}

#[test]
fn should_cycle_and_set_playback_speed() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");

    state
        .execute_playback(PlaybackCommand::CycleSpeedForward)
        .expect("cycle forward");
    assert!((state.playback_snapshot().speed - 1.25).abs() < f64::EPSILON);

    state
        .execute_playback(PlaybackCommand::CycleSpeedBackward)
        .expect("cycle backward");
    assert!((state.playback_snapshot().speed - 1.0).abs() < f64::EPSILON);

    state
        .execute_playback(PlaybackCommand::SetSpeed(1.5))
        .expect("set speed");
    assert!((state.playback_snapshot().speed - 1.5).abs() < f64::EPSILON);

    let error = state
        .dispatch_playback(PlaybackCommand::SetSpeed(8.0))
        .expect_err("reject invalid speed");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));
}

#[test]
fn should_play_queue_index() {
    let mut state = test_state();
    let dir = open_two_demo_tracks(&mut state);

    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("play index 0");

    let snapshot = state.playback_snapshot();
    assert!(snapshot.queue[0].is_current);
    assert_eq!(snapshot.state, PlaybackState::Playing);
    assert_eq!(state.current_section(), NavigationSection::Player);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_seek_forward_when_duration_is_unknown() {
    assert_eq!(
        relative_seek_target(Duration::from_secs(30), None, 10),
        Duration::from_secs(40)
    );
    assert_eq!(
        relative_seek_target(Duration::from_secs(5), None, -10),
        Duration::ZERO
    );
}

#[test]
fn should_clamp_relative_seek_when_duration_is_known() {
    assert_eq!(
        relative_seek_target(Duration::from_secs(170), Some(Duration::from_secs(180)), 10),
        Duration::from_secs(180)
    );
    assert_eq!(
        relative_seek_target(
            Duration::from_secs(170),
            Some(Duration::from_secs(180)),
            -10
        ),
        Duration::from_secs(160)
    );
}

#[test]
fn should_handle_extreme_relative_seek_deltas() {
    let current = Duration::from_secs(30);
    assert_eq!(
        relative_seek_target(current, None, i64::MIN),
        Duration::ZERO
    );
    assert_eq!(
        relative_seek_target(current, None, i64::MAX),
        Duration::from_secs(30 + i64::MAX as u64)
    );
}

#[test]
fn should_not_enqueue_demo_when_load_fails() {
    let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
    let error = state
        .dispatch_playback(PlaybackCommand::LoadDemo)
        .expect_err("load demo should fail");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));

    let snapshot = state.playback_snapshot();
    assert!(snapshot.queue.is_empty());
    assert!(snapshot.current_media.is_none());
    assert_eq!(state.current_section(), NavigationSection::Home);
}

#[test]
fn should_keep_existing_queue_when_demo_load_fails() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    let queue_len = state.queue.len();
    let current_index = state.queue.current_index();

    state.engine = Box::new(FailingLoadEngine::always_fail());
    let error = state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect_err("load demo should fail");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));
    assert_eq!(state.queue.len(), queue_len);
    assert_eq!(state.queue.current_index(), current_index);
}

#[test]
fn should_only_resume_meaningful_positions() {
    assert!(!should_resume(
        Duration::ZERO,
        Some(Duration::from_secs(180)),
        false
    ));
    assert!(!should_resume(
        Duration::from_secs(5),
        Some(Duration::from_secs(180)),
        false
    ));
    assert!(should_resume(
        Duration::from_secs(6),
        Some(Duration::from_secs(180)),
        false
    ));
    assert!(!should_resume(
        Duration::from_secs(176),
        Some(Duration::from_secs(180)),
        false
    ));
    assert!(should_resume(Duration::from_secs(30), None, false));
    assert!(!should_resume(Duration::from_secs(30), None, true));
    assert!(should_resume(
        Duration::from_secs(30),
        Some(Duration::from_secs(180)),
        true
    ));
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
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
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
            .is_some_and(|message| message.contains("drive root")),
        "expected library_message for rejected root"
    );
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
    let sample = fs::read(resolve_demo_media_path().expect("resolve demo WAV"))
        .expect("read demo WAV fixture");
    fs::write(album.join("Scan Song.wav"), sample).expect("write audio fixture");
    fs::write(dir.join("readme.txt"), b"not audio").expect("write non-audio fixture");

    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
    state
        .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
            dir.clone(),
        )))
        .expect("start scan");
    assert!(state.playback_snapshot().is_scanning);

    let snapshot = wait_for_scan(&mut state);
    assert_eq!(snapshot.library.len(), 1, "{snapshot:?}");
    assert_eq!(snapshot.library[0].title, "Scan Song");
    assert_eq!(snapshot.library[0].subtitle, "Local audio");
    assert!(
        snapshot.library_message.as_deref().is_some_and(|message| {
            message.starts_with(
                "Scanned 1 file(s): imported/updated 1, unchanged 0, skipped 0, pruned 0",
            )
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
            message.contains("imported/updated 0")
                && message.contains("unchanged 1")
                && message.contains("pruned 0")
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
            message.contains("imported/updated 0") && message.contains("pruned 1")
        }),
        "unexpected prune message: {:?}",
        pruned.library_message
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_persist_progress_and_resume_library_item_and_history_entry() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let source = PathBuf::from("F:/library/Song.wav");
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

    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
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
    assert_eq!(playing.title(), "Song Title");
    assert!(playing.position < Duration::from_secs(1));

    state
        .execute_playback(PlaybackCommand::ClearQueue)
        .expect("clear queue");
    assert_eq!(
        state.playback_snapshot().title(),
        "Song Title",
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

    let mut resumed =
        AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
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

    let mut from_history =
        AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    from_history
        .execute_playback(PlaybackCommand::PlayHistoryItem(history_id))
        .expect("play history entry");
    let from_history_snapshot = from_history.playback_snapshot();
    assert_eq!(from_history_snapshot.state, PlaybackState::Playing);
    assert_eq!(from_history_snapshot.title(), "Song Title");
    assert!(from_history_snapshot.position >= Duration::from_secs(42));
}

#[test]
fn should_validate_http_urls_for_open_url() {
    assert!(validate_http_url("https://example.com/a.mp3").is_ok());
    assert!(validate_http_url("http://example.com/a.mp3").is_ok());
    assert!(validate_http_url("ftp://example.com/a.mp3").is_err());
    assert!(validate_http_url("").is_err());
    assert!(validate_http_url("https://example.com/a\tb.mp3").is_err());
    assert_eq!(
        validate_http_url("https://example.com/a b.mp3").expect("space ok"),
        "https://example.com/a%20b.mp3"
    );
    assert_eq!(
        validate_http_url("  HTTPS://Example.com/A b.mp3  ").expect("uppercase scheme"),
        "https://Example.com/A%20b.mp3"
    );
    assert!(validate_http_url("https://").is_err());
    assert!(validate_http_url("https:///path").is_err());
    assert!(validate_http_url("https://exa mple.com/a.mp3").is_err());
    assert!(validate_http_url("https://example.com/a\u{0000}b").is_err());
}

#[test]
fn should_open_paths_and_play_first_audio_file() {
    let path = resolve_demo_media_path().expect("demo path");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![
            path.clone(),
            PathBuf::from("F:/not-audio.txt"),
        ]))
        .expect("open paths");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.state, PlaybackState::Playing);
    assert!(snapshot.queue[0].is_current);

    // Open Files probes + upserts on the slow library lane; the dirty flag
    // then triggers an async cache refresh polled through playback_snapshot.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snapshot = state.playback_snapshot();
        if !snapshot.library.is_empty() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "opened audio did not appear in library snapshot: {snapshot:?}"
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(library.list_library().expect("list").len(), 1);
}

#[test]
fn should_not_enqueue_open_paths_when_first_load_fails() {
    let path = resolve_demo_media_path().expect("demo path");
    let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
    let error = state
        .execute_playback(PlaybackCommand::OpenPaths(vec![path]))
        .expect_err("first file load should fail");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));
    assert!(
        state.queue.is_empty(),
        "failed load must not pollute the queue"
    );
    assert!(state.playback_snapshot().queue.is_empty());
}

/// Rejects `.txt` loads; otherwise delegates to [`MockEngine`].
struct RejectTxtEngine {
    inner: MockEngine,
}

impl RejectTxtEngine {
    fn new() -> Self {
        Self {
            inner: MockEngine::new(),
        }
    }
}

impl MediaEngine for RejectTxtEngine {
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        if let MediaSource::File(path) = source {
            let is_txt = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"));
            if is_txt {
                return Err(EngineError::LoadFailed(
                    "text files are not playable".into(),
                ));
            }
        }
        self.inner.load(source)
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

    fn take_runtime_error(&mut self) -> Option<String> {
        self.inner.take_runtime_error()
    }
}

#[test]
fn should_skip_leading_unplayable_file_and_open_next() {
    let demo = resolve_demo_media_path().expect("demo path");
    let dir = std::env::temp_dir().join("crystal-player-open-paths-skip");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let reject = dir.join("notes.txt");
    fs::write(&reject, b"not audio").expect("write txt");

    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state =
        AppState::with_engine_and_library(Box::new(RejectTxtEngine::new()), library.clone());
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![
            reject.clone(),
            demo.clone(),
        ]))
        .expect("should open demo after skipping txt");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.state, PlaybackState::Playing);
    assert!(snapshot.queue[0].is_current);
    let message = snapshot.library_message.expect("skip notice");
    assert!(message.contains("skipped"), "{message}");

    let _ = fs::remove_dir_all(&dir);
}

/// Rejects one specific path; otherwise delegates to [`MockEngine`].
struct RejectPathEngine {
    reject: PathBuf,
    inner: MockEngine,
}

impl RejectPathEngine {
    fn new(reject: PathBuf) -> Self {
        Self {
            reject,
            inner: MockEngine::new(),
        }
    }
}

impl MediaEngine for RejectPathEngine {
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        if let MediaSource::File(path) = source {
            if path == &self.reject {
                return Err(EngineError::LoadFailed("injected load failure".into()));
            }
        }
        self.inner.load(source)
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

    fn take_runtime_error(&mut self) -> Option<String> {
        self.inner.take_runtime_error()
    }
}

#[test]
fn should_skip_leading_audio_file_when_engine_load_fails() {
    let demo = resolve_demo_media_path().expect("demo path");
    let dir = std::env::temp_dir().join("crystal-player-open-paths-engine-skip");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let bad = dir.join("corrupt.wav");
    fs::copy(&demo, &bad).expect("copy wav with audio extension");

    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = AppState::with_engine_and_library(
        Box::new(RejectPathEngine::new(absolute_library_path(&bad))),
        library,
    );
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![bad, demo.clone()]))
        .expect("should open demo after engine rejected leading wav");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.state, PlaybackState::Playing);
    let message = snapshot.library_message.expect("skip notice");
    assert!(message.contains("skipped"), "{message}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_skip_non_audio_companions_after_playable_head() {
    let demo = resolve_demo_media_path().expect("demo path");
    let dir = std::env::temp_dir().join("crystal-player-open-paths-companion");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let companion = dir.join("readme.txt");
    fs::write(&companion, b"notes").expect("write txt");

    let mut state = AppState::with_engine(Box::new(MockEngine::new()));
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![demo, companion]))
        .expect("open demo");
    let snapshot = state.playback_snapshot();
    assert_eq!(
        snapshot.queue.len(),
        1,
        "txt companion must not enter queue"
    );
    assert_eq!(snapshot.state, PlaybackState::Playing);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_let_engine_validate_uncommon_media_extensions_in_open_paths() {
    let dir = std::env::temp_dir().join("crystal-player-open-paths-uncommon-ext");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let uncommon = dir.join("clip.3gp");
    fs::write(&uncommon, b"not-a-real-container").expect("write file");

    let mut state = AppState::with_engine(Box::new(MockEngine::new()));
    state
        .execute_playback(PlaybackCommand::OpenPaths(vec![uncommon]))
        .expect("unknown non-document extension should reach the engine");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.state, PlaybackState::Playing);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_skip_missing_local_files_when_restoring_session() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .save_session_queue(&SessionQueue {
            entries: vec![
                SessionQueueEntry {
                    source: MediaSource::File(PathBuf::from(
                        "F:/crystal-player/missing-session-track.mp3",
                    )),
                    title: "Missing".into(),
                },
                SessionQueueEntry {
                    source: MediaSource::Url("https://example.com/keep.mp3".into()),
                    title: "Keep".into(),
                },
            ],
            current_index: Some(0),
        })
        .expect("save session");

    let mut restored =
        AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    let snapshot = restored.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.queue[0].title, "Keep");
    assert!(snapshot.queue[0].is_current);
    assert!(!snapshot.is_playing());

    restored.persist_session_queue_sync();
    let cleaned = library.load_session_queue().expect("load cleaned");
    assert_eq!(cleaned.entries.len(), 1);
    assert_eq!(cleaned.current_index, Some(0));
}

#[test]
fn should_open_https_url_into_queue() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
    state
        .execute_playback(PlaybackCommand::OpenUrl(
            "https://example.com/stream.mp3".into(),
        ))
        .expect("open url");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.state, PlaybackState::Playing);
    assert!(snapshot.is_streaming());
    assert!(snapshot.title().contains("example.com"));
}

#[test]
fn should_report_failed_stream_load_without_polluting_queue() {
    let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
    let error = state
        .execute_playback(PlaybackCommand::OpenUrl(
            "https://example.com/live.mp3".into(),
        ))
        .expect_err("stream load should fail");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));
    let snapshot = state.playback_snapshot();
    assert!(snapshot.queue.is_empty());
    let message = snapshot.library_message.expect("library message");
    assert!(message.contains("Failed to open stream"), "{message}");
    assert!(!message.contains("Opening stream"), "{message}");
}

#[test]
fn should_restore_session_queue_without_autoplay() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    {
        let mut state =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        state
            .execute_playback(PlaybackCommand::OpenUrl(
                "https://example.com/one.mp3".into(),
            ))
            .expect("open first");
        state
            .execute_playback(PlaybackCommand::OpenUrl(
                "https://example.com/two.mp3".into(),
            ))
            .expect("open second");
        state.persist_session_queue_sync();
    }
    let mut restored =
        AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    let snapshot = restored.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 2);
    assert!(!snapshot.is_playing());
    assert_eq!(snapshot.state, PlaybackState::Idle);
    assert!(snapshot.queue[1].is_current);
}

#[test]
fn should_keep_optimistic_favorite_while_write_is_pending() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: PathBuf::from("F:/library/Optimistic.wav"),
            title: "Optimistic".into(),
            artist: None,
            album: None,
            duration: Some(Duration::from_secs(30)),
            thumbnail: None,
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    // Resolve id without consuming a post-toggle dirty flag.
    let id = state.playback_snapshot().library[0].id;

    state
        .execute_playback(PlaybackCommand::ToggleFavorite(id))
        .expect("favorite");

    // Stale LoadCaches reply (empty favorites) must not clear the optimistic
    // star while the write is pending or another dirty refresh is queued.
    let library_rows = library.list_library().expect("library");
    state.apply_library_cache_snapshot_for_test(LibraryCacheSnapshot {
        library: library_rows,
        history: Vec::new(),
        favorite_ids: HashSet::new(),
        resume_positions: HashMap::new(),
        message: None,
    });
    assert!(
        state.favorite_ids_for_test().contains(&id),
        "optimistic favorite must survive a stale cache snapshot"
    );
    state.persist_session_queue_sync();
    assert_eq!(library.list_favorites().expect("favorites").len(), 1);
}

#[test]
fn should_toggle_favorites_in_snapshot_and_store() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: PathBuf::from("F:/library/Favorite.wav"),
            title: "Favorite".into(),
            artist: None,
            album: None,
            duration: Some(Duration::from_secs(30)),
            thumbnail: None,
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    let id = state.playback_snapshot().library[0].id;
    assert!(!state.playback_snapshot().library[0].is_favorite);

    state
        .execute_playback(PlaybackCommand::ToggleFavorite(id))
        .expect("favorite");
    assert!(state.playback_snapshot().library[0].is_favorite);
    state.persist_session_queue_sync();
    assert_eq!(library.list_favorites().expect("favorites").len(), 1);

    state
        .execute_playback(PlaybackCommand::ToggleFavorite(id))
        .expect("unfavorite");
    assert!(!state.playback_snapshot().library[0].is_favorite);
    state.persist_session_queue_sync();
    assert!(library.list_favorites().expect("favorites").is_empty());
}

#[test]
fn should_reuse_view_caches_until_library_or_history_changes() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: PathBuf::from("F:/library/Cached.wav"),
            title: "Cached".into(),
            artist: None,
            album: None,
            duration: Some(Duration::from_secs(120)),
            thumbnail: None,
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");
    library
        .record_progress(&PlaybackProgress {
            source_path: PathBuf::from("F:/library/Cached.wav"),
            title: "Cached".into(),
            position: Duration::from_secs(30),
            duration: Some(Duration::from_secs(120)),
        })
        .expect("seed progress");
    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
    let first = state.playback_snapshot();
    assert_eq!(first.library.len(), 1);
    assert_eq!(first.history.len(), 1);
    let second = state.playback_snapshot();
    assert!(Arc::ptr_eq(&first.library, &second.library));
    assert!(Arc::ptr_eq(&first.history, &second.history));

    state
        .execute_playback(PlaybackCommand::ToggleFavorite(first.library[0].id))
        .expect("favorite");
    let third = state.playback_snapshot();
    assert!(third.library[0].is_favorite);
    assert!(!Arc::ptr_eq(&first.library, &third.library));
    assert!(Arc::ptr_eq(&first.history, &third.history));
}

#[test]
fn should_expose_synchronous_video_target_result_for_default_engine() {
    let mut state = test_state();
    state
        .begin_set_video_target(Some(VideoTarget { window_handle: 1 }))
        .expect("begin video target on mock engine");
    assert!(!state.is_video_target_pending());
    assert!(matches!(state.take_video_target_result(), Some(Ok(()))));
    assert!(state.take_video_target_result().is_none());
    state
        .begin_set_video_target(None)
        .expect("detach video target on mock engine");
    assert!(matches!(state.take_video_target_result(), Some(Ok(()))));
}

#[test]
fn should_defer_demo_load_until_async_engine_replies() {
    let (engine, control) = DeferredLoadEngine::new();
    let mut state = AppState::with_engine(Box::new(engine));

    state
        .dispatch_playback(PlaybackCommand::LoadDemo)
        .expect("begin async LoadDemo");
    let pending = state.playback_snapshot();
    assert!(pending.is_refreshing, "{pending:?}");
    assert!(pending.is_load_pending, "{pending:?}");
    assert!(pending.queue.is_empty());
    assert_eq!(state.current_section(), NavigationSection::Home);
    assert!(
        state.execute_playback(PlaybackCommand::Play).is_err(),
        "playback commands should be rejected while a load is pending"
    );

    complete_deferred_load(&control, true);
    let loaded = state.playback_snapshot();
    assert_eq!(loaded.state, PlaybackState::Paused);
    assert_eq!(loaded.queue.len(), 1);
    assert!(loaded.queue[0].is_current);
    assert_eq!(state.current_section(), NavigationSection::Player);
    assert!(!loaded.is_refreshing);
}

#[test]
fn should_cancel_pending_load_without_running_its_action() {
    let (engine, control) = DeferredLoadEngine::new();
    let mut state = AppState::with_engine(Box::new(engine));
    state
        .dispatch_playback(PlaybackCommand::LoadDemo)
        .expect("begin async LoadDemo");
    let pending = state.playback_snapshot();
    assert!(pending.is_load_pending);

    state
        .dispatch_playback(PlaybackCommand::CancelLoad)
        .expect("cancel pending load");
    let cancelled = state.playback_snapshot();
    assert!(!cancelled.is_load_pending);
    assert!(cancelled.queue.is_empty());
    assert_eq!(state.current_section(), NavigationSection::Home);
    assert_eq!(state.status_message(), Some("Load canceled."));
    assert_eq!(control.lock().expect("control").requests.len(), 1);
}

#[test]
fn should_try_next_open_paths_candidate_after_async_load_failure() {
    let dir = std::env::temp_dir().join("crystal-player-open-paths-async-retry");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let first = absolute_library_path(&dir.join("first.wav"));
    let second = absolute_library_path(&dir.join("second.wav"));
    fs::write(&first, b"first").expect("write first");
    fs::write(&second, b"second").expect("write second");

    let (engine, control) = DeferredLoadEngine::new();
    let mut state = AppState::with_engine(Box::new(engine));
    state
        .dispatch_playback(PlaybackCommand::OpenPaths(vec![first, second]))
        .expect("begin async OpenPaths");
    let pending = state.playback_snapshot();
    assert!(pending.is_refreshing);
    assert!(pending.queue.is_empty());
    assert_eq!(control.lock().expect("control").requests.len(), 1);

    complete_deferred_load(&control, false);
    let retrying = state.playback_snapshot();
    assert!(retrying.is_refreshing);
    assert!(retrying.queue.is_empty());
    let requests = control.lock().expect("control").requests.clone();
    assert_eq!(requests.len(), 2);
    match &requests[1] {
        MediaSource::File(path) => {
            assert_eq!(
                path.file_name().and_then(|name| name.to_str()),
                Some("second.wav")
            )
        }
        other => panic!("unexpected second candidate: {other:?}"),
    }

    complete_deferred_load(&control, true);
    let finished = state.playback_snapshot();
    assert_eq!(finished.state, PlaybackState::Playing);
    assert_eq!(finished.queue.len(), 1);
    assert!(finished.queue[0].is_current);
    assert_eq!(state.current_section(), NavigationSection::Player);
    assert!(
        finished
            .library_message
            .as_deref()
            .is_some_and(|message| message.contains("skipped 1"))
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_report_async_stream_load_failure_without_polluting_queue() {
    let (engine, control) = DeferredLoadEngine::new();
    let mut state = AppState::with_engine(Box::new(engine));
    state
        .dispatch_playback(PlaybackCommand::OpenUrl(
            "https://example.com/live.mp3".into(),
        ))
        .expect("begin async OpenUrl");
    let pending = state.playback_snapshot();
    assert!(pending.is_refreshing);
    assert!(pending.queue.is_empty());

    complete_deferred_load(&control, false);
    let failed = state.playback_snapshot();
    assert!(failed.queue.is_empty());
    assert!(!failed.is_refreshing);
    assert!(
        failed
            .library_message
            .as_deref()
            .is_some_and(|message| message.contains("Failed to open stream"))
    );
}
