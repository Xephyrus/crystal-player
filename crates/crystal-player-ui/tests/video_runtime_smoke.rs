//! Opt-in real libmpv + Windows HWND video embedding smoke test.
//!
//! Run manually with `pwsh -File scripts/check.ps1 -UiSmoke` (or set
//! `CRYSTAL_MPV_SMOKE=1` and enable the engine `mpv` feature). Default CI skips
//! it; never add it to the default `-MpvSmoke` headless gate.
//!
//! Regression history: the pre-fix test parented a visible `VideoHost` to
//! `GetDesktopWindow()`, which triggered persistent DWM taskbar composition
//! glitches. Keep the host under this test-private, hidden/off-screen popup.

#![cfg(windows)]

use crystal_player_application::VideoTarget;
use crystal_player_domain::MediaSource;
use crystal_player_engine::create_default_engine;
use crystal_player_ui::platform::{OverlayCutouts, VideoHost};
use gpui::{bounds, point, px, size};
use std::env;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

/// Private off-screen parent for the test child HWND.
///
/// Do not attach the video host to the real desktop window: if a smoke run is
/// interrupted while libmpv is initializing, a visible desktop child would
/// remain on screen and can confuse Explorer's taskbar rendering. This hidden
/// popup is owned by the test process and disappears with it.
struct SmokeParent(HWND);

impl Drop for SmokeParent {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: `self.0` is the test-owned window created below.
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }
}

fn create_smoke_parent() -> windows::core::Result<SmokeParent> {
    // SAFETY: all string/pointer parameters are static or null; the returned
    // HWND is owned by the guard and destroyed on drop.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("Crystal Player video smoke"),
            WS_POPUP,
            -32000,
            -32000,
            320,
            180,
            None,
            None,
            None,
            None,
        )?
    };
    Ok(SmokeParent(hwnd))
}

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

    let parent = create_smoke_parent().expect("create hidden smoke-test parent window");
    let mut host = VideoHost::create(parent.0.0 as u64).expect("create video host child");
    let host_bounds = bounds(point(px(0.0), px(0.0)), size(px(320.0), px(180.0)));
    assert!(
        host.set_bounds(host_bounds, 1.0, true, OverlayCutouts::default())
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
        host.set_bounds(host_bounds, 1.0, false, OverlayCutouts::default())
            .expect("hide video host")
    );
    drop(host);
}
