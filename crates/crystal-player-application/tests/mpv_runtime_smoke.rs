//! Opt-in smoke test for the real libmpv backend.
//!
//! Run from the workspace after `scripts/setup-mpv-windows.ps1` has found the
//! DLL and import library:
//!
//! ```powershell
//! $env:CRYSTAL_MPV_SMOKE = '1'
//! cargo test -p crystal-player-application --features crystal-player-engine/mpv `
//!     --test mpv_runtime_smoke -- --nocapture
//! ```
//!
//! Without `CRYSTAL_MPV_SMOKE=1` the test returns immediately, so the normal
//! Mock-based CI stays independent of a native libmpv installation. The test
//! generates its own multi-second WAV instead of relying on the tiny demo file.

use crystal_player_application::{AppState, NavigationSection, PlaybackCommand, PlaybackSnapshot};
use crystal_player_domain::{MediaSource, MediaTrackKind, PlaybackState};
use crystal_player_engine::create_default_engine;
use crystal_player_infrastructure::{
    FsLocalMediaMetadata, FsMediaScanner, repositories::SqliteMediaLibrary,
};
use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const WAIT_LIMIT: Duration = Duration::from_secs(10);
const TEST_SECONDS: u32 = 4;
const SAMPLE_RATE: u32 = 16_000;
const COVER_PNG: &[u8] = include_bytes!("../../../resources/demo/cover.png");

fn wait_for(
    state: &mut AppState,
    description: &str,
    predicate: impl Fn(&PlaybackSnapshot) -> bool,
) -> PlaybackSnapshot {
    let deadline = Instant::now() + WAIT_LIMIT;
    loop {
        let snapshot = state.playback_snapshot();
        if predicate(&snapshot) {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {description}; last snapshot: {snapshot:?}"
        );
        thread::sleep(Duration::from_millis(25));
    }
}

/// Writes a quiet 16-bit mono PCM WAV with a short tone, enough for mpv to
/// drive real playback for several seconds.
fn write_test_wav(path: &Path, seconds: u32) {
    let frames = SAMPLE_RATE * seconds;
    let data_len = frames * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for frame in 0..frames {
        let phase = (frame % 400) as f32 / 400.0 * std::f32::consts::TAU;
        let sample = (phase.sin() * 100.0) as i16;
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    let mut file = fs::File::create(path).expect("create test WAV");
    file.write_all(&bytes).expect("write test WAV");
}

#[test]
fn should_handle_real_mpv_eof_queue_replay_and_stop() {
    if env::var_os("CRYSTAL_MPV_SMOKE").is_none() {
        eprintln!(
            "skipping real mpv smoke test; set CRYSTAL_MPV_SMOKE=1 and enable the engine mpv feature"
        );
        return;
    }

    let original_dir = env::current_dir().expect("current dir");
    let temp_root =
        env::temp_dir().join(format!("crystal-player-mpv-smoke-{}", std::process::id()));
    let demo_dir = temp_root.join("resources").join("demo");
    fs::create_dir_all(&demo_dir).expect("create smoke fixture dirs");
    write_test_wav(&demo_dir.join("sample.wav"), TEST_SECONDS);
    write_test_wav(&demo_dir.join("second.wav"), TEST_SECONDS);
    fs::write(demo_dir.join("cover.png"), COVER_PNG).expect("write cover fixture");
    env::set_current_dir(&temp_root).expect("switch to smoke fixture cwd");

    let created = create_default_engine();
    let startup_notice = created.startup_notice.clone();
    assert!(
        startup_notice.is_none(),
        "libmpv did not start; enable crystal-player-engine/mpv and make the DLL visible: {startup_notice:?}"
    );
    // Hermetic library: never touch the user's real %APPDATA% database here.
    let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
    let mut state = AppState::with_engine_and_library_ports(
        created.engine,
        library,
        Arc::new(FsMediaScanner),
        Arc::new(FsLocalMediaMetadata),
    );

    state
        .dispatch_playback(PlaybackCommand::OpenPaths(vec![
            demo_dir.join("sample.wav"),
        ]))
        .expect("open generated local fixture via real mpv");
    wait_for(&mut state, "local fixture to start playing", |snapshot| {
        snapshot.state == PlaybackState::Playing
            && snapshot.current_media.is_some()
            && snapshot.queue.len() == 1
    });
    assert_eq!(state.current_section(), NavigationSection::Player);
    let loaded = state.playback_snapshot();
    assert_eq!(loaded.state, PlaybackState::Playing);
    assert!(
        !loaded.has_video(),
        "sidecar cover art must not enter the video path: {loaded:?}"
    );
    let duration = loaded.duration.expect("mpv duration");
    assert!(
        duration >= Duration::from_secs(3) && duration <= Duration::from_secs(5),
        "expected the generated ~{TEST_SECONDS}s WAV; got {duration:?} (MockEngine would report 180s)"
    );
    assert!(loaded.current_media.is_some());

    // Mute to keep verification quiet; it does not change playback timing.
    state
        .dispatch_playback(PlaybackCommand::SetMuted(true))
        .expect("mute");
    let playing = wait_for(&mut state, "Playing after opening fixture", |snapshot| {
        snapshot.state == PlaybackState::Playing
    });
    let position_before = playing.position;
    thread::sleep(Duration::from_millis(700));
    let advanced = state.playback_snapshot();
    assert_eq!(
        advanced.state,
        PlaybackState::Playing,
        "should still be playing: {advanced:?}"
    );
    assert!(
        advanced.position > position_before + Duration::from_millis(300),
        "position should advance while Playing: {:?} -> {:?}",
        position_before,
        advanced.position
    );

    // Real EOF: mpv pauses with keep-open and reports eof-reached instead of
    // sending EndFile(eof). The engine must still reach Ended.
    let near_end = duration.saturating_sub(Duration::from_millis(600));
    state
        .dispatch_playback(PlaybackCommand::Seek(near_end))
        .expect("seek near end");
    let ended = wait_for(&mut state, "Ended after seeking near the end", |snapshot| {
        snapshot.state == PlaybackState::Ended
    });
    assert_eq!(ended.queue.len(), 1);
    assert!(ended.queue[0].is_current);
    assert!(!ended.has_next);

    // Replay from Ended must seek back to zero before unpausing; simply
    // clearing keep-open's pause flag would not restart playback.
    state
        .dispatch_playback(PlaybackCommand::TogglePlayPause)
        .expect("replay after Ended");
    // The position cached right after the play RPC can briefly lag behind the
    // seek; wait for both the Playing state and the restarted position.
    let replay_started = wait_for(
        &mut state,
        "Playing after replay at a restarted position",
        |snapshot| {
            snapshot.state == PlaybackState::Playing
                && snapshot.position < duration - Duration::from_secs(1)
        },
    );
    thread::sleep(Duration::from_millis(350));
    let replay_later = state.playback_snapshot();
    assert!(
        replay_later.position > replay_started.position,
        "replay position should advance: {:?} -> {:?}",
        replay_started.position,
        replay_later.position
    );

    // Stopped must survive passive mpv property events / Refresh.
    state
        .dispatch_playback(PlaybackCommand::Stop)
        .expect("stop via real mpv");
    thread::sleep(Duration::from_millis(500));
    let stopped = state.playback_snapshot();
    assert_eq!(
        stopped.state,
        PlaybackState::Stopped,
        "Stopped must not be overwritten by a passive Refresh: {stopped:?}"
    );
    assert_eq!(stopped.position, Duration::ZERO);

    // Replaying the stopped single-item queue must reuse its existing row.
    state
        .dispatch_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("replay the stopped queue row");
    wait_for(
        &mut state,
        "stopped queue row to start playing",
        |snapshot| {
            snapshot.state == PlaybackState::Playing
                && snapshot.queue.len() == 1
                && snapshot.queue[0].is_current
        },
    );
    let one_item = state.playback_snapshot();
    assert_eq!(one_item.queue.len(), 1);
    assert!(one_item.queue[0].is_current);

    // Queue auto-advance with the real backend: open a second local file so
    // the queue has two items, then play the first and let it end naturally.
    state
        .dispatch_playback(PlaybackCommand::OpenPaths(vec![
            demo_dir.join("second.wav"),
        ]))
        .expect("open second test track");
    wait_for(
        &mut state,
        "second test track to finish loading",
        |snapshot| {
            snapshot.state == PlaybackState::Playing
                && snapshot.queue.len() == 2
                && snapshot.queue[1].is_current
        },
    );
    let two_items = state.playback_snapshot();
    assert_eq!(two_items.queue.len(), 2);
    assert!(two_items.queue[1].is_current);

    state
        .dispatch_playback(PlaybackCommand::PlayQueueIndex(0))
        .expect("play queue index 0");
    wait_for(
        &mut state,
        "Playing queue[0] before auto-advance",
        |snapshot| snapshot.state == PlaybackState::Playing && snapshot.queue[0].is_current,
    );
    state
        .dispatch_playback(PlaybackCommand::Seek(near_end))
        .expect("seek near end of queue[0]");
    let auto_advanced = wait_for(
        &mut state,
        "auto-advance to queue[1] after real EOF",
        |snapshot| snapshot.queue[1].is_current,
    );
    assert!(
        matches!(
            auto_advanced.state,
            PlaybackState::Playing | PlaybackState::Ended
        ),
        "unexpected state after auto-advance: {auto_advanced:?}"
    );
    let final_ended = wait_for(
        &mut state,
        "Ended after the final queued track",
        |snapshot| snapshot.state == PlaybackState::Ended,
    );
    assert!(final_ended.queue[1].is_current);
    assert!(!final_ended.has_next);

    drop(state);
    env::set_current_dir(&original_dir).ok();
    fs::remove_dir_all(&temp_root).ok();
}

#[test]
fn should_detect_real_video_track_without_a_video_window() {
    if env::var_os("CRYSTAL_MPV_SMOKE").is_none() {
        eprintln!(
            "skipping real mpv video-track smoke test; set CRYSTAL_MPV_SMOKE=1 and enable the engine mpv feature"
        );
        return;
    }
    let created = create_default_engine();
    assert!(
        created.startup_notice.is_none(),
        "libmpv did not start: {:?}",
        created.startup_notice
    );
    let mut engine = created.engine;
    engine
        .load(&MediaSource::Url(
            "av://lavfi:testsrc=size=320x240:rate=15".into(),
        ))
        .expect("load lavfi video source");
    engine.poll();
    assert!(
        engine.has_video_track(),
        "a real video track must be detectable before attaching an HWND"
    );
    engine.stop().expect("stop lavfi video");
}

#[test]
fn should_report_real_mpv_audio_tracks_without_a_video_window() {
    if env::var_os("CRYSTAL_MPV_SMOKE").is_none() {
        eprintln!(
            "skipping real mpv track-list smoke test; set CRYSTAL_MPV_SMOKE=1 and enable the engine mpv feature"
        );
        return;
    }
    let created = create_default_engine();
    assert!(
        created.startup_notice.is_none(),
        "libmpv did not start: {:?}",
        created.startup_notice
    );
    let mut engine = created.engine;
    engine
        .load(&MediaSource::Url(
            "av://lavfi:sine=frequency=440:duration=1".into(),
        ))
        .expect("load lavfi audio source");
    engine.poll();
    let tracks = engine.tracks();
    assert!(
        tracks
            .iter()
            .any(|track| track.kind == MediaTrackKind::Audio && track.id > 0),
        "real mpv should report an audio track: {tracks:?}"
    );
    let audio_id = tracks
        .iter()
        .find(|track| track.kind == MediaTrackKind::Audio)
        .expect("audio track")
        .id;
    engine
        .select_audio_track(audio_id)
        .expect("select the reported audio track");
    assert!(
        engine
            .tracks()
            .iter()
            .any(|track| track.kind == MediaTrackKind::Audio && track.selected),
        "selected audio track should be reflected in track-list"
    );
    engine.stop().expect("stop lavfi audio");
}

#[test]
fn should_seek_exactly_and_capture_png_frame_without_video_window() {
    if env::var_os("CRYSTAL_MPV_SMOKE").is_none() {
        eprintln!(
            "skipping real mpv capture smoke test; set CRYSTAL_MPV_SMOKE=1 and enable the engine mpv feature"
        );
        return;
    }
    let created = create_default_engine();
    assert!(
        created.startup_notice.is_none(),
        "libmpv did not start: {:?}",
        created.startup_notice
    );
    let mut engine = created.engine;
    engine
        .load(&MediaSource::Url(
            "av://lavfi:testsrc=size=320x240:rate=15:duration=2".into(),
        ))
        .expect("load lavfi video source");
    engine.play().expect("start lavfi video");
    thread::sleep(Duration::from_millis(120));
    engine
        .seek(Duration::from_millis(900))
        .expect("exact seek on lavfi video");
    thread::sleep(Duration::from_millis(120));
    let path = env::temp_dir().join(format!(
        "crystal-player-mpv-capture-{}.png",
        std::process::id()
    ));
    let _ = fs::remove_file(&path);
    engine
        .save_video_frame(&path)
        .expect("save current mpv video frame");
    let bytes = fs::read(&path).expect("read captured frame");
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "capture must be PNG"
    );
    assert!(bytes.len() > 64, "capture must contain image data");
    let _ = fs::remove_file(&path);
    engine.stop().expect("stop lavfi video");
}
