//! Opt-in real libmpv + Windows HWND video embedding smoke test.
//!
//! Run with `CRYSTAL_MPV_SMOKE=1` and the engine `mpv` feature enabled (or use
//! `pwsh -File scripts/check.ps1 -MpvSmoke`). Default CI skips it.

#![cfg(windows)]

use crystal_player_application::VideoTarget;
use crystal_player_domain::MediaSource;
use crystal_player_engine::create_default_engine;
use crystal_player_ui::platform::VideoHost;
use gpui::{bounds, point, px, size};
use std::env;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

#[test]
fn should_embed_real_mpv_video_into_video_host_hwnd() {
    if env::var_os("CRYSTAL_MPV_SMOKE").is_none() {
        eprintln!(
            "skipping real mpv video embed smoke; set CRYSTAL_MPV_SMOKE=1 and enable crystal-player-engine/mpv"
        );
        return;
    }

    let created = create_default_engine();
    assert!(
        created.startup_notice.is_none(),
        "libmpv did not start: {:?}",
        created.startup_notice
    );

    let parent = unsafe { GetDesktopWindow() };
    let mut host = VideoHost::create(parent.0 as u64).expect("create video host child");
    let host_bounds = bounds(point(px(0.0), px(0.0)), size(px(320.0), px(180.0)));
    assert!(
        host.set_bounds(host_bounds, 1.0, true)
            .expect("show video host")
    );

    let mut engine = created.engine;
    engine
        .load(&MediaSource::Url(
            "av://lavfi:testsrc=size=320x240:rate=15".into(),
        ))
        .expect("load lavfi video");
    engine.play().expect("play lavfi video");

    let target = VideoTarget {
        window_handle: host.hwnd_u64(),
    };
    let begin_started = Instant::now();
    engine
        .begin_set_video_target(Some(target))
        .expect("begin video target attach");
    assert!(
        engine.has_pending_video_target(),
        "mpv target attach should be asynchronous"
    );
    assert!(
        begin_started.elapsed() < Duration::from_millis(100),
        "begin_set_video_target blocked for {:?}",
        begin_started.elapsed()
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut attach_result = None;
    let mut video_size = None;
    while Instant::now() < deadline {
        engine.poll();
        if attach_result.is_none() {
            attach_result = engine.poll_video_target();
        }
        video_size = engine.video_size();
        if attach_result.is_some() && video_size.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(30));
    }
    assert!(
        matches!(attach_result, Some(Ok(()))),
        "video attach result: {attach_result:?}"
    );
    assert!(
        video_size.is_some(),
        "embedding did not publish a video frame size"
    );

    engine
        .begin_set_video_target(None)
        .expect("begin video target detach");
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut detach_result = None;
    while Instant::now() < deadline {
        engine.poll();
        if let Some(result) = engine.poll_video_target() {
            detach_result = Some(result);
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(
        matches!(detach_result, Some(Ok(()))),
        "video detach result: {detach_result:?}"
    );
    engine.stop().expect("stop lavfi video");

    assert!(
        host.set_bounds(host_bounds, 1.0, false)
            .expect("hide video host")
    );
    drop(host);
}
