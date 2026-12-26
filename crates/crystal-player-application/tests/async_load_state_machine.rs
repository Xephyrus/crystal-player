//! Deterministic async media-load state-machine tests (no libmpv required).

use crystal_player_application::{AppState, NavigationSection, PlaybackCommand};
use crystal_player_common::absolute_library_path;
use crystal_player_domain::{MediaItem, MediaSource, PlaybackState};
use crystal_player_engine::{EngineError, MediaEngine, MockEngine};
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

    fn take_runtime_error(&mut self) -> Option<String> {
        self.inner.take_runtime_error()
    }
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
    assert_eq!(state.status_message(), Some("已取消加载。"));
    assert_eq!(control.lock().expect("control").requests.len(), 1);
}

#[test]
fn should_discard_cancelled_load_even_when_worker_returns_ok() {
    let (engine, control) = DeferredLoadEngine::new();
    let mut state = AppState::with_engine(Box::new(engine));
    state
        .dispatch_playback(PlaybackCommand::LoadDemo)
        .expect("begin async LoadDemo");
    // Worker finishes successfully before AppState observes cancel.
    complete_deferred_load(&control, true);
    state
        .dispatch_playback(PlaybackCommand::CancelLoad)
        .expect("cancel after worker success");
    let cancelled = state.playback_snapshot();
    assert!(!cancelled.is_load_pending);
    assert!(
        cancelled.queue.is_empty(),
        "cancelled Ok must not run the post-load queue action"
    );
    assert_eq!(state.current_section(), NavigationSection::Home);
    assert_eq!(state.status_message(), Some("已取消加载。"));
    assert_ne!(cancelled.state, PlaybackState::Playing);
    assert!(
        cancelled.current_media.is_none(),
        "cancelled Ok must unload engine media the queue never accepted"
    );
    assert_eq!(cancelled.state, PlaybackState::Idle);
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
            .is_some_and(|message| message.contains("跳过 1"))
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
            .is_some_and(|message| message.contains("打开流媒体失败"))
    );
}
