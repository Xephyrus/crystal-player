use super::*;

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
                    lane: None,
                },
                SessionQueueEntry {
                    source: MediaSource::Url("https://example.com/keep.mp3".into()),
                    title: "Keep".into(),
                    lane: None,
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
    assert!(snapshot.queue[0].is_stream);
    assert!(!snapshot.queue[0].is_video);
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
    assert!(message.contains("打开流媒体失败"), "{message}");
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
fn should_hydrate_restored_queue_thumbnail_from_library() {
    let dir = temp_test_dir("queue-thumbnail-hydration");
    let path = dir.join("clip.mp4");
    fs::write(&path, b"mp4").expect("write clip");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: path.clone(),
            title: "Clip".into(),
            artist: None,
            album: None,
            duration: Some(Duration::from_secs(42)),
            thumbnail: Some(PathBuf::from("F:/covers/clip.jpg")),
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");
    library
        .save_session_queue(&SessionQueue {
            entries: vec![SessionQueueEntry {
                source: MediaSource::File(path),
                title: "Clip".into(),
                lane: None,
            }],
            current_index: Some(0),
        })
        .expect("save session");

    let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(
        snapshot.queue[0].thumbnail.as_deref(),
        Some(Path::new("F:/covers/clip.jpg"))
    );
    assert!(snapshot.queue[0].is_video);
    assert!(!snapshot.queue[0].is_stream);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_persist_and_restore_both_queue_lanes() {
    let dir = temp_test_dir("dual-lane-session");
    let audio = dir.join("audio.wav");
    let video = dir.join("video.mp4");
    fs::write(&audio, b"audio").expect("write audio");
    fs::write(&video, b"video").expect("write video");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));

    let mut first = AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    first.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(audio.clone()),
        true,
    );
    first.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(video.clone()),
        true,
    );
    assert_eq!(first.active_lane(), QueueLane::Video);

    let session = first.session_queue_snapshot();
    assert_eq!(session.entries.len(), 2, "both lanes must be saved");
    let saved_current = session.current_index;
    assert_eq!(saved_current, Some(0), "active video lane comes first");
    library.save_session_queue(&session).expect("save session");

    let mut restored = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
    let video_view = restored.playback_snapshot();
    assert_eq!(video_view.queue_lane, QueueLane::Video);
    assert_eq!(video_view.queue.len(), 1);
    assert!(video_view.queue[0].is_current);
    assert!(video_view.queue[0].is_video);

    restored.activate_lane(QueueLane::Audio);
    let audio_view = restored.playback_snapshot();
    assert_eq!(audio_view.queue_lane, QueueLane::Audio);
    assert_eq!(audio_view.queue.len(), 1);
    assert!(audio_view.queue[0].is_current);
    assert!(!audio_view.queue[0].is_video);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_restore_explicit_video_lane_for_unusual_container() {
    let dir = temp_test_dir("unusual-video-session");
    let audio = dir.join("song.wav");
    let video = dir.join("clip.3gp");
    fs::write(&audio, b"audio").expect("write audio");
    fs::write(&video, b"video").expect("write video");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));

    let mut first = AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
    first.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(audio.clone()),
        true,
    );
    first.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(video.clone()),
        true,
    );
    let session = first.session_queue_snapshot();
    assert_eq!(session.entries[0].lane, Some(SessionQueueLane::Video));
    assert_eq!(session.entries[1].lane, Some(SessionQueueLane::Audio));
    library.save_session_queue(&session).expect("save session");

    let mut restored = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
    let snapshot = restored.playback_snapshot();
    assert_eq!(snapshot.queue_lane, QueueLane::Video);
    assert_eq!(snapshot.queue.len(), 1);
    assert_eq!(snapshot.queue[0].title, "clip.3gp");
    assert!(
        snapshot.queue[0].is_video,
        "engine-confirmed video lane must mark unknown-suffix rows as video"
    );
    assert_eq!(snapshot.audio_queue_len, 1);

    let _ = fs::remove_dir_all(&dir);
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
