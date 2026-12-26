use super::*;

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
    let mut state = with_fs_library(Box::new(MockEngine::new()), library.clone());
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
fn should_skip_leading_unplayable_file_and_open_next() {
    let demo = resolve_demo_media_path().expect("demo path");
    let dir = std::env::temp_dir().join("crystal-player-open-paths-skip");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let reject = dir.join("notes.txt");
    fs::write(&reject, b"not audio").expect("write txt");

    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = with_fs_library(Box::new(RejectTxtEngine::new()), library.clone());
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
    assert!(message.contains("跳过"), "{message}");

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
fn should_skip_leading_audio_file_when_engine_load_fails() {
    let demo = resolve_demo_media_path().expect("demo path");
    let dir = std::env::temp_dir().join("crystal-player-open-paths-engine-skip");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    let bad = dir.join("corrupt.wav");
    fs::copy(&demo, &bad).expect("copy wav with audio extension");

    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = with_fs_library(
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
    assert!(message.contains("跳过"), "{message}");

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
