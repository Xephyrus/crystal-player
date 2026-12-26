use super::*;

#[test]
fn should_shuffle_to_a_different_in_bounds_queue_index() {
    for len in 2..=8 {
        for current in 0..len {
            for seed in [0u128, 1, 12_345_678, u128::MAX] {
                let next = shuffled_next_index(len, current, seed);
                assert!(next < len);
                assert_ne!(next, current);
            }
        }
    }
}

#[test]
fn should_keep_current_lane_when_demo_load_fails() {
    let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/clip.mp4")),
        true,
    );
    assert_eq!(state.active_lane(), QueueLane::Video);

    let error = state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect_err("demo load should fail");
    assert!(matches!(error, PlaybackCommandError::Engine(_)));
    assert_eq!(
        state.active_lane(),
        QueueLane::Video,
        "failed LoadDemo must not swap lanes"
    );
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue_lane, QueueLane::Video);
    assert_eq!(snapshot.queue.len(), 1);
    assert!(snapshot.queue[0].is_video);
    assert!(snapshot.queue[0].is_current);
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
    assert_eq!(
        snapshot
            .current_media
            .as_ref()
            .map(|media| media.source.clone()),
        Some(MediaSource::Url(DEMO_MEDIA_URL.to_owned())),
        "Load Demo must use the hosted demo URL"
    );
    assert_eq!(snapshot.state, PlaybackState::Paused);
    assert_eq!(snapshot.duration, Some(Duration::from_secs(180)));
    assert_eq!(snapshot.queue.len(), 1);
    assert!(snapshot.queue[0].is_current);
    assert!(
        snapshot
            .current_media
            .as_ref()
            .and_then(|media| media.thumbnail.as_ref())
            .is_some(),
        "LoadDemo stamps the generated PNG audio placeholder as the cover"
    );
}

#[test]
fn should_reject_toggle_without_media_and_record_status() {
    let mut state = test_state();
    let error = state
        .dispatch_playback(PlaybackCommand::TogglePlayPause)
        .expect_err("toggle without media");

    assert_eq!(error, PlaybackCommandError::NoMedia);
    assert_eq!(state.status_message(), Some("当前没有已加载的媒体。"));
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
fn should_reuse_demo_row_on_stashed_audio_lane_and_switch_lanes() {
    let mut demo_item = MediaItem::from_url(DEMO_MEDIA_URL.to_owned());
    demo_item.thumbnail = resolve_demo_cover_path();
    let mut state = test_state();
    // Start on a video queue; put the demo row into the inactive audio lane.
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/clip.mp4")),
        true,
    );
    state.push_on_lane(QueueLane::Audio, demo_item, false);
    assert_eq!(state.active_lane(), QueueLane::Video);

    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo from inactive lane");
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.queue_lane, QueueLane::Audio);
    assert_eq!(snapshot.queue.len(), 1, "demo row must be reused");
    assert!(snapshot.queue[0].is_current);
    assert_eq!(snapshot.state, PlaybackState::Playing);

    state.activate_lane(QueueLane::Video);
    let video = state.playback_snapshot();
    assert_eq!(video.queue_lane, QueueLane::Video);
    assert_eq!(video.queue.len(), 1, "inactive video lane must survive");
}

#[test]
fn should_play_next_on_playing_lane_while_browsing_other() {
    let mut state = AppState::with_engine(Box::new(MockEngine::new().with_video_track(true)));
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/a.mp4")),
        true,
    );
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/b.mp4")),
        false,
    );
    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("play first video");
    state.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(PathBuf::from("F:/music/song.wav")),
        false,
    );
    state
        .execute_playback(PlaybackCommand::SelectQueueLane(QueueLane::Audio))
        .expect("browse audio while video plays");
    assert_eq!(state.active_lane(), QueueLane::Audio);
    let browsing = state.playback_snapshot();
    assert!(
        browsing.has_next,
        "transport follows the playing video lane"
    );
    assert!(
        browsing.queue.iter().all(|row| !row.is_current),
        "audio browse list must not claim the playing video as current"
    );

    state
        .execute_playback(PlaybackCommand::PlayNext)
        .expect("next should advance the playing video lane");
    let after = state.playback_snapshot();
    assert_eq!(after.queue_lane, QueueLane::Video);
    assert!(after.queue[1].is_current);
    assert!(
        after
            .current_media
            .as_ref()
            .is_some_and(|m| matches!(&m.source, MediaSource::File(p) if p.ends_with("b.mp4")))
    );
}

#[test]
fn should_keep_browsed_lane_when_next_has_no_target() {
    let mut state = AppState::with_engine(Box::new(MockEngine::new().with_video_track(true)));
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/only.mp4")),
        true,
    );
    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("play only video");
    state.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(PathBuf::from("F:/music/song.wav")),
        false,
    );
    state
        .execute_playback(PlaybackCommand::SelectQueueLane(QueueLane::Audio))
        .expect("browse audio while video plays");
    assert_eq!(state.active_lane(), QueueLane::Audio);

    state
        .execute_playback(PlaybackCommand::PlayNext)
        .expect_err("terminal video has no next item");
    assert_eq!(
        state.active_lane(),
        QueueLane::Audio,
        "a failed Next must not switch the viewed queue lane"
    );
}

#[test]
fn should_keep_browsed_lane_when_manual_mode_reaches_eof() {
    let mut state = AppState::with_engine(Box::new(MockEngine::new().with_video_track(true)));
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/manual.mp4")),
        true,
    );
    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("play only video");
    state.settings.advance_mode = crate::PlaybackAdvanceMode::Manual;
    let duration = state.engine_duration().expect("duration");
    state
        .execute_playback(PlaybackCommand::Seek(duration))
        .expect("reach EOF");
    state.poll_engine();

    state.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(PathBuf::from("F:/music/browse.wav")),
        false,
    );
    state
        .execute_playback(PlaybackCommand::SelectQueueLane(QueueLane::Audio))
        .expect("browse audio after EOF");
    let snapshot = state.playback_snapshot();
    assert_eq!(
        state.active_lane(),
        QueueLane::Audio,
        "Manual EOF must not bounce the user back to the playing lane"
    );
    assert_eq!(snapshot.queue_lane, QueueLane::Audio);
}

#[test]
fn should_switch_viewed_queue_lane_without_losing_either_lane() {
    let mut state = test_state();
    state.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(PathBuf::from("F:/music/song.wav")),
        true,
    );
    state.push_on_lane(
        QueueLane::Video,
        MediaItem::from_file_path(PathBuf::from("F:/clips/clip.mp4")),
        true,
    );
    assert_eq!(state.active_lane(), QueueLane::Video);

    state
        .execute_playback(PlaybackCommand::SelectQueueLane(QueueLane::Audio))
        .expect("switch view to audio lane");
    let audio = state.playback_snapshot();
    assert_eq!(audio.queue_lane, QueueLane::Audio);
    assert_eq!(audio.queue.len(), 1);
    assert_eq!(audio.audio_queue_len, 1);
    assert_eq!(audio.video_queue_len, 1);
    assert!(!audio.queue[0].is_video);

    state
        .execute_playback(PlaybackCommand::SelectQueueLane(QueueLane::Video))
        .expect("switch view back to video lane");
    let video = state.playback_snapshot();
    assert_eq!(video.queue_lane, QueueLane::Video);
    assert_eq!(video.queue.len(), 1);
    assert!(video.queue[0].is_video);
    assert_eq!(video.audio_queue_len, 1);
    assert_eq!(video.video_queue_len, 1);
}

#[test]
fn should_remove_move_and_play_next_queue_rows() {
    let mut state = test_state();
    for (index, name) in ["a", "b", "c"].iter().enumerate() {
        state.push_on_lane(
            QueueLane::Audio,
            MediaItem::from_file_path(PathBuf::from(format!("F:/music/{name}.wav"))),
            index == 0,
        );
    }
    let titles = |state: &mut AppState| -> Vec<String> {
        state
            .playback_snapshot()
            .queue
            .iter()
            .map(|entry| entry.title.clone())
            .collect()
    };
    assert_eq!(titles(&mut state), ["a.wav", "b.wav", "c.wav"]);

    state
        .execute_playback(PlaybackCommand::MoveQueueIndex { from: 2, to: 1 })
        .expect("move c before b");
    assert_eq!(titles(&mut state), ["a.wav", "c.wav", "b.wav"]);
    assert!(state.playback_snapshot().queue[0].is_current);

    // Row index 2 (b) was after current a; promote it to immediately next.
    state
        .execute_playback(PlaybackCommand::PlayQueueIndexNext(2))
        .expect("play b next");
    assert_eq!(titles(&mut state), ["a.wav", "b.wav", "c.wav"]);

    state
        .execute_playback(PlaybackCommand::RemoveQueueIndex(1))
        .expect("remove b");
    assert_eq!(titles(&mut state), ["a.wav", "c.wav"]);
    assert!(state.playback_snapshot().queue[0].is_current);

    state
        .execute_playback(PlaybackCommand::RemoveQueueIndex(0))
        .expect("remove current a");
    let remaining = state.playback_snapshot();
    assert_eq!(remaining.queue.len(), 1);
    assert_eq!(remaining.queue[0].title, "c.wav");
    assert!(remaining.queue[0].is_current);
}

#[test]
fn should_queue_library_items_append_or_play_next() {
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[
            ScannedMedia {
                source_path: PathBuf::from("F:/library/song-a.wav"),
                title: "Song A".into(),
                artist: None,
                album: None,
                duration: Some(Duration::from_secs(30)),
                thumbnail: None,
                file_size_bytes: None,
                mtime_ms: None,
            },
            ScannedMedia {
                source_path: PathBuf::from("F:/library/song-b.wav"),
                title: "Song B".into(),
                artist: None,
                album: None,
                duration: Some(Duration::from_secs(30)),
                thumbnail: None,
                file_size_bytes: None,
                mtime_ms: None,
            },
        ])
        .expect("seed library");
    let mut state = with_fs_library(Box::new(MockEngine::new()), library);
    state.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(PathBuf::from("F:/music/first.wav")),
        true,
    );
    let entries = state.playback_snapshot().library.clone();
    let id_a = entries
        .iter()
        .find(|entry| entry.title == "Song A")
        .expect("Song A")
        .id;
    let id_b = entries
        .iter()
        .find(|entry| entry.title == "Song B")
        .expect("Song B")
        .id;

    state
        .dispatch_playback(PlaybackCommand::QueueLibraryItem {
            id: id_a,
            play_next: false,
        })
        .expect("append song a");
    state
        .dispatch_playback(PlaybackCommand::QueueLibraryItem {
            id: id_b,
            play_next: false,
        })
        .expect("append song b");
    let appended: Vec<String> = state
        .playback_snapshot()
        .queue
        .iter()
        .map(|entry| entry.title.clone())
        .collect();
    assert_eq!(appended, ["first.wav", "song-a.wav", "song-b.wav"]);
    assert!(state.playback_snapshot().queue[0].is_current);

    state
        .dispatch_playback(PlaybackCommand::QueueLibraryItem {
            id: id_b,
            play_next: true,
        })
        .expect("play song b next");
    let promoted: Vec<String> = state
        .playback_snapshot()
        .queue
        .iter()
        .map(|entry| entry.title.clone())
        .collect();
    assert_eq!(promoted, ["first.wav", "song-b.wav", "song-a.wav"]);
    assert!(
        state
            .status_message()
            .is_some_and(|message| message.contains("下一首播放")),
        "successful queueing should give visible feedback"
    );
}

#[test]
fn should_remove_missing_library_item_when_played() {
    let dir = temp_test_dir("missing-library-file");
    let path = dir.join("gone.mp4");
    fs::write(&path, b"temporary video").expect("write temp media");
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    library
        .upsert_scanned_media(&[ScannedMedia {
            source_path: path.clone(),
            title: "Gone".into(),
            artist: None,
            album: None,
            duration: None,
            thumbnail: None,
            file_size_bytes: None,
            mtime_ms: None,
        }])
        .expect("seed library");
    let mut state = with_fs_library(
        Box::new(MockEngine::new().with_video_track(true)),
        library.clone(),
    );
    let id = state.playback_snapshot().library[0].id;
    fs::remove_file(&path).expect("delete media");

    let error = state
        .execute_playback(PlaybackCommand::PlayLibraryItem(id))
        .expect_err("missing media must fail");
    assert!(matches!(
        error,
        PlaybackCommandError::Library(LibraryError::MissingFile(_))
    ));
    assert!(state.playback_snapshot().library.is_empty());
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !library.list_library().expect("read library").is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "DB row was not deleted"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_move_engine_detected_video_from_audio_lane_to_video_lane() {
    let mut state = AppState::with_engine(Box::new(MockEngine::new().with_video_track(true)));
    state.push_on_lane(
        QueueLane::Audio,
        MediaItem::from_file_path(PathBuf::from("F:/clips/unusual.3gp")),
        true,
    );
    let before = state.playback_snapshot();
    assert_eq!(before.queue_lane, QueueLane::Audio);
    assert_eq!(before.queue.len(), 1);
    assert!(
        !before.queue[0].is_video,
        "unknown suffix starts optimistically as audio before the engine confirms"
    );

    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("load unusual video container");
    let after = state.playback_snapshot();
    assert_eq!(after.queue_lane, QueueLane::Video);
    assert_eq!(after.queue.len(), 1);
    assert!(after.queue[0].is_video);
    assert!(after.queue[0].is_current);
    assert_eq!(after.state, PlaybackState::Playing);
    assert_eq!(after.audio_queue_len, 0);
    assert_eq!(after.video_queue_len, 1);

    state
        .execute_playback(PlaybackCommand::SelectQueueLane(QueueLane::Audio))
        .expect("switch to audio lane");
    let audio = state.playback_snapshot();
    assert!(
        audio.queue.is_empty(),
        "loaded row must be moved, not duplicated across lanes"
    );
    assert_eq!(audio.video_queue_len, 1);
}

#[test]
fn should_remember_playback_preferences_and_last_section() {
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::SetVolume(0.35))
        .expect("set volume");
    state
        .execute_playback(PlaybackCommand::ToggleMute)
        .expect("toggle mute");
    state
        .execute_playback(PlaybackCommand::SetSpeed(1.5))
        .expect("set speed");
    state.navigate_to(NavigationSection::Library);
    let settings = state.settings();
    assert_eq!(settings.volume, 0.35);
    assert!(settings.is_muted);
    assert_eq!(settings.playback_speed, 1.5);
    assert_eq!(settings.last_section, NavigationSection::Library);
}

#[test]
fn should_select_audio_subtitle_tracks_and_add_external_subtitle() {
    use crystal_player_domain::{MediaTrack, MediaTrackKind};

    let track = |id, kind, title: Option<&str>, selected| MediaTrack {
        id,
        kind,
        title: title.map(str::to_owned),
        language: None,
        codec: None,
        selected,
        external: false,
    };
    let mut state = AppState::with_engine(Box::new(MockEngine::new().with_tracks(vec![
        track(1, MediaTrackKind::Audio, Some("English"), true),
        track(2, MediaTrackKind::Audio, Some("Chinese"), false),
        track(3, MediaTrackKind::Subtitle, Some("English"), false),
        track(4, MediaTrackKind::Subtitle, None, true),
    ])));
    assert_eq!(state.playback_snapshot().tracks.len(), 4);

    state
        .execute_playback(PlaybackCommand::SelectAudioTrack(2))
        .expect("select second audio track");
    let snapshot = state.playback_snapshot();
    assert!(
        snapshot
            .tracks
            .iter()
            .any(|track| track.kind == MediaTrackKind::Audio && track.id == 2 && track.selected)
    );
    assert!(
        snapshot
            .tracks
            .iter()
            .any(|track| track.kind == MediaTrackKind::Audio && track.id == 1 && !track.selected)
    );

    state
        .execute_playback(PlaybackCommand::SelectSubtitleTrack(Some(3)))
        .expect("select subtitle track");
    let snapshot = state.playback_snapshot();
    assert!(
        snapshot
            .tracks
            .iter()
            .any(|track| track.kind == MediaTrackKind::Subtitle && track.id == 3 && track.selected)
    );
    state
        .execute_playback(PlaybackCommand::SelectSubtitleTrack(None))
        .expect("disable subtitles");
    assert!(
        state
            .playback_snapshot()
            .tracks
            .iter()
            .filter(|track| track.kind == MediaTrackKind::Subtitle)
            .all(|track| !track.selected)
    );

    state
        .execute_playback(PlaybackCommand::AddSubtitleFile(PathBuf::from(
            "F:/subs/custom.srt",
        )))
        .expect("add external subtitle");
    let snapshot = state.playback_snapshot();
    let external = snapshot
        .tracks
        .iter()
        .find(|track| track.external)
        .expect("external subtitle track");
    assert_eq!(external.title.as_deref(), Some("custom"));
    assert!(external.selected);
    assert_eq!(snapshot.tracks.len(), 5);

    assert!(
        state
            .execute_playback(PlaybackCommand::SelectAudioTrack(999))
            .is_err()
    );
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
fn should_loop_back_to_first_item_after_last_ends() {
    let mut state = test_state();
    let dir = open_two_demo_tracks(&mut state);
    state.settings.advance_mode = crate::PlaybackAdvanceMode::Loop;
    state
        .execute_playback(PlaybackCommand::PlayQueueIndex(1))
        .expect("select last queue item");
    assert!(state.playback_snapshot().is_playing());
    let duration = state.engine_duration().expect("duration");
    state
        .execute_playback(PlaybackCommand::Seek(duration))
        .expect("seek last item to end");
    state.poll_engine();
    assert_eq!(state.queue.current_index(), Some(1));
    let snapshot = state.playback_snapshot();
    assert!(
        snapshot.queue[0].is_current,
        "loop mode should wrap from the last item to the first"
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
fn should_clear_sticky_overlay_when_engine_no_longer_owns_media() {
    // Simulate mpv's failed-load path: engine Idle with no media while AppState
    // still held a sticky overlay from the previous track.
    let mut state = test_state();
    state
        .execute_playback(PlaybackCommand::LoadDemo)
        .expect("load demo");
    assert!(state.playback_snapshot().current_media.is_some());

    let _ = state.engine.clear_media();
    state.playing_item = Some(MediaItem {
        id: "stale".into(),
        source: MediaSource::Url("https://example.com/stale.mp3".into()),
        title: "stale".into(),
        duration: None,
        thumbnail: None,
    });
    state.sync_sticky_media_with_engine_for_test();

    let snapshot = state.playback_snapshot();
    assert!(snapshot.current_media.is_none());
    assert_eq!(snapshot.state, PlaybackState::Idle);
    let selected = state.queue.current_index();
    assert_eq!(
        snapshot
            .queue
            .iter()
            .filter(|row| row.is_current)
            .map(|row| row.index)
            .collect::<Vec<_>>(),
        selected.into_iter().collect::<Vec<_>>(),
        "with no engine media, is_current must mean the selected queue row only"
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
fn should_clear_library_message_on_demand() {
    let mut state = test_state();
    state.set_library_message("scan failed");
    assert!(state.playback_snapshot().library_message.is_some());
    state.clear_library_message();
    assert!(state.playback_snapshot().library_message.is_none());
}

#[test]
fn should_resume_stream_after_duration_arrives() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let ready = Arc::new(AtomicBool::new(false));
    let mut state = AppState::with_engine(Box::new(
        MockEngine::new().with_duration_gate(Arc::clone(&ready)),
    ));
    let url = "https://example.com/stream.mp3";
    state
        .resume_positions
        .insert(PathBuf::from(url), Duration::from_secs(42));
    state
        .execute_playback(PlaybackCommand::OpenUrl(url.to_owned()))
        .expect("open stream");
    assert!(
        state.pending_stream_resume.is_some(),
        "stream resume must wait for duration"
    );
    assert!(
        state.engine.get_position() < Duration::from_secs(1),
        "must not seek to the saved resume point before duration is known"
    );

    ready.store(true, Ordering::SeqCst);
    let _ = state.playback_snapshot();
    assert!(state.pending_stream_resume.is_none());
    let resumed = state.engine.get_position();
    assert!(
        resumed >= Duration::from_secs(42) && resumed < Duration::from_secs(43),
        "expected resume near 42s, got {resumed:?}"
    );
}

#[test]
fn should_not_clobber_user_seek_with_deferred_stream_resume() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let ready = Arc::new(AtomicBool::new(false));
    let mut state = AppState::with_engine(Box::new(
        MockEngine::new().with_duration_gate(Arc::clone(&ready)),
    ));
    let url = "https://example.com/stream.mp3";
    state
        .resume_positions
        .insert(PathBuf::from(url), Duration::from_secs(42));
    state
        .execute_playback(PlaybackCommand::OpenUrl(url.to_owned()))
        .expect("open stream");
    assert!(state.pending_stream_resume.is_some());

    state
        .execute_playback(PlaybackCommand::Seek(Duration::from_secs(10)))
        .expect("user seek while resume is deferred");
    assert!(
        state.pending_stream_resume.is_none(),
        "user seek must cancel deferred stream resume"
    );

    ready.store(true, Ordering::SeqCst);
    let _ = state.playback_snapshot();
    let position = state.engine.get_position();
    assert!(
        position >= Duration::from_secs(10) && position < Duration::from_secs(11),
        "deferred resume must not overwrite the user seek, got {position:?}"
    );
}

#[test]
fn should_keep_original_stream_resume_target_while_autosave_is_pending() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let ready = Arc::new(AtomicBool::new(false));
    let mut state = AppState::with_engine(Box::new(
        MockEngine::new().with_duration_gate(Arc::clone(&ready)),
    ));
    let url = "https://example.com/stream-resume.mp3";
    state
        .resume_positions
        .insert(PathBuf::from(url), Duration::from_secs(42));
    state
        .execute_playback(PlaybackCommand::OpenUrl(url.to_owned()))
        .expect("open stream");
    assert!(state.pending_stream_resume.is_some());

    // Emulate playback reaching 6s and an autosave / pause writing progress while
    // mpv has not published duration yet.
    state
        .engine
        .seek(Duration::from_secs(6))
        .expect("move mock stream position");
    state.persist_current_progress();
    state.persist_current_progress_brief();
    assert_eq!(
        state.resume_positions.get(&PathBuf::from(url)),
        Some(&Duration::from_secs(42)),
        "pending stream resume must not be overwritten by autosave/pause"
    );

    // Even if another path mutates the resume map, the pending target is
    // immutable and must still win when duration arrives.
    state
        .resume_positions
        .insert(PathBuf::from(url), Duration::from_secs(6));
    ready.store(true, Ordering::SeqCst);
    let _ = state.playback_snapshot();
    assert!(state.pending_stream_resume.is_none());
    let resumed = state.engine.get_position();
    assert!(
        resumed >= Duration::from_secs(42) && resumed < Duration::from_secs(43),
        "expected original 42s target, got {resumed:?}"
    );
}

#[test]
fn should_cancel_deferred_stream_resume_on_stop() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let ready = Arc::new(AtomicBool::new(false));
    let mut state = AppState::with_engine(Box::new(
        MockEngine::new().with_duration_gate(Arc::clone(&ready)),
    ));
    let url = "https://example.com/stream-stop.mp3";
    state
        .resume_positions
        .insert(PathBuf::from(url), Duration::from_secs(42));
    state
        .execute_playback(PlaybackCommand::OpenUrl(url.to_owned()))
        .expect("open stream");
    assert!(state.pending_stream_resume.is_some());

    state
        .execute_playback(PlaybackCommand::Stop)
        .expect("stop stream while resume is pending");
    assert!(state.pending_stream_resume.is_none());
    ready.store(true, Ordering::SeqCst);
    let snapshot = state.playback_snapshot();
    assert_eq!(snapshot.state, PlaybackState::Stopped);
    assert!(
        state.engine.get_position() < Duration::from_secs(1),
        "stopped stream must not seek back to the old resume target"
    );
}
