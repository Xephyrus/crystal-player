//! Direct libmpv operations that must run on the media worker thread.

use crystal_player_common::{
    DEFAULT_PLAYBACK_SPEED, DEFAULT_VOLUME, MAX_PLAYBACK_SPEED, MAX_VOLUME, MIN_PLAYBACK_SPEED,
    MIN_VOLUME,
};
use crystal_player_domain::{MediaItem, MediaSource, MediaTrack, MediaTrackKind};
use libmpv2::Mpv;
use libmpv2::events::{Event, PropertyData};
use libmpv2::mpv_end_file_reason;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

use crate::EngineError;
pub(crate) use crate::state_machine::playback_state_from_flags;

/// Local files usually open quickly; keep headroom for slow disks / large tags.
const LOAD_WAIT_TIMEOUT_FILE: Duration = Duration::from_secs(15);
/// http(s) loads fail faster so a hung host cannot pin the UI for a full 15s.
const LOAD_WAIT_TIMEOUT_URL: Duration = Duration::from_secs(8);
/// Matches [`LOAD_WAIT_TIMEOUT_URL`] so libmpv aborts network I/O before our wait.
const NETWORK_TIMEOUT_SECS: i64 = 8;

/// Maps libmpv errors into engine errors.
pub(crate) fn map_mpv_error(context: &str, error: libmpv2::Error) -> EngineError {
    EngineError::PlaybackFailed(format!("{context}: {error}"))
}

/// Creates an audio-first libmpv instance (`vo=null`, no terminal).
///
/// Video pixels stay disabled until [`attach_video_target`] sets `wid` and a
/// real VO. Headless CI / Mock paths never call attach.
pub(crate) fn create_mpv() -> Result<Mpv, EngineError> {
    Mpv::with_initializer(|init| {
        init.set_option("vo", "null")?;
        init.set_option("terminal", "no")?;
        init.set_option("idle", "yes")?;
        // Keep the last frame/file so Stop/Ended can resume without reloading.
        init.set_option("keep-open", "yes")?;
        // Precise seeks decode from the prior keyframe to the target (libmpv
        // flushes decoder buffers). Keep framedrop=yes (mpv default) so frames
        // *before* the target are not presented — framedrop=no paints those
        // intermediate frames into the HWND and looks like a shake/flash, and
        // pairs badly with hwdec on some Windows builds.
        init.set_option("hr-seek", "yes")?;
        init.set_option("hr-seek-framedrop", "yes")?;
        init.set_option("osc", "no")?;
        init.set_option("input-default-bindings", "no")?;
        init.set_option("input-vo-keyboard", "no")?;
        // Embedded wid window should not steal focus or create a top-level chrome.
        init.set_option("force-window", "no")?;
        init.set_option("input-cursor", "no")?;
        // HWND covers the full GPUI stage; mpv letterboxes/pillarboxes centered
        // inside it so fullscreen / maximize do not morph from the top-left.
        init.set_option("keepaspect", "yes")?;
        init.set_option("video-align-x", 0.0)?;
        init.set_option("video-align-y", 0.0)?;
        // The app renders its own cover art from lofty metadata. Never let mpv
        // select embedded/sidecar cover art as a "video track" (otherwise an
        // ordinary audio file with cover.png would enter the HWND video path).
        init.set_option("audio-display", "no")?;
        init.set_option("cover-art-auto", "no")?;
        // Bound network open attempts so Open URL cannot hang until the UI wait.
        init.set_option("network-timeout", NETWORK_TIMEOUT_SECS)?;
        Ok(())
    })
    .map_err(|error| EngineError::Initialization(error.to_string()))
}

/// Embeds libmpv video into the given native window handle (`HWND` as `i64`).
///
/// If `vo=gpu` fails after `wid` is set, rolls back to `vo=null` / `wid=0` so
/// callers never observe a half-attached target that skip-detach would miss.
pub(crate) fn attach_video_target(mpv: &Mpv, window_handle: u64) -> Result<(), EngineError> {
    let wid = window_handle as i64;
    mpv.set_property("wid", wid)
        .map_err(|error| map_mpv_error("set wid", error))?;
    // Switch off the audio-only VO so frames present into the embedded window.
    if let Err(error) = mpv.set_property("vo", "gpu") {
        // Best-effort rollback; ignore secondary failures after logging.
        if let Err(rollback) = mpv.set_property("vo", "null") {
            warn!(%rollback, "failed to roll back vo=null after vo=gpu failure");
        }
        if let Err(rollback) = mpv.set_property("wid", 0i64) {
            warn!(%rollback, "failed to roll back wid=0 after vo=gpu failure");
        }
        return Err(map_mpv_error("set vo=gpu", error));
    }
    // Re-assert centering after VO switch — some gpu paths reset align/aspect.
    let _ = mpv.set_property("keepaspect", "yes");
    let _ = mpv.set_property("video-align-x", 0.0);
    let _ = mpv.set_property("video-align-y", 0.0);
    Ok(())
}

/// Detaches the embedded VO and returns to audio-only `vo=null`.
///
/// Always attempts both steps so a partially attached target cannot linger.
/// Idempotent when already detached.
pub(crate) fn detach_video_target(mpv: &Mpv) -> Result<(), EngineError> {
    // Prefer null VO first so a destroyed HWND is not painted into.
    let mut first_error = None;
    if let Err(error) = mpv.set_property("vo", "null") {
        warn!(%error, "failed to set vo=null while detaching video target");
        first_error = Some(map_mpv_error("set vo=null", error));
    }
    if let Err(error) = mpv.set_property("wid", 0i64) {
        warn!(%error, "failed to clear wid while detaching video target");
        if first_error.is_none() {
            first_error = Some(map_mpv_error("clear wid", error));
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// Reads the current decoded video size when a video track is active.
pub(crate) fn read_video_size(mpv: &Mpv) -> Option<(u32, u32)> {
    if current_video_is_albumart(mpv) {
        return None;
    }
    let width = mpv.get_property::<i64>("dwidth").ok().filter(|w| *w > 0)? as u32;
    let height = mpv.get_property::<i64>("dheight").ok().filter(|h| *h > 0)? as u32;
    Some((width, height))
}

/// Returns whether a video track is selected, even before `dwidth` is known.
///
/// With `vo=null`, some files never publish a positive `dwidth` until a real VO
/// is attached. Relying only on frame size creates a chicken-egg where the UI
/// never calls [`attach_video_target`]. `vid > 0` breaks that loop.
pub(crate) fn read_has_video_track(mpv: &Mpv) -> bool {
    if current_video_is_albumart(mpv) {
        return false;
    }
    if read_video_size(mpv).is_some() {
        return true;
    }
    mpv.get_property::<i64>("vid")
        .ok()
        .is_some_and(|track_id| track_id > 0)
}

/// Reads audio and subtitle tracks through mpv's property expansion API.
/// mpv exposes `track-list/count` and `track-list/N/{id,type,title,lang,...}`,
/// which avoids parsing the JSON form of the whole track-list property.
pub(crate) fn read_tracks(mpv: &Mpv) -> Vec<MediaTrack> {
    let count = mpv
        .get_property::<i64>("track-list/count")
        .unwrap_or(0)
        .clamp(0, 256);
    let mut tracks = Vec::new();
    for index in 0..count {
        let kind = match mpv
            .get_property::<String>(&format!("track-list/{index}/type"))
            .as_deref()
        {
            Ok("audio") => MediaTrackKind::Audio,
            Ok("sub") => MediaTrackKind::Subtitle,
            _ => continue,
        };
        let Ok(id) = mpv.get_property::<i64>(&format!("track-list/{index}/id")) else {
            continue;
        };
        if id <= 0 {
            continue;
        }
        let text = |name: &str| -> Option<String> {
            mpv.get_property::<String>(&format!("track-list/{index}/{name}"))
                .ok()
                .filter(|value| !value.trim().is_empty())
        };
        tracks.push(MediaTrack {
            id,
            kind,
            title: text("title"),
            language: text("lang"),
            codec: text("codec"),
            selected: mpv
                .get_property::<bool>(&format!("track-list/{index}/selected"))
                .unwrap_or(false),
            external: mpv
                .get_property::<bool>(&format!("track-list/{index}/external"))
                .unwrap_or(false),
        });
    }
    tracks
}

/// Cover art is exposed as a video track by mpv; it must not drive the video
/// embedding UI. The property is available on modern mpv; on older builds the
/// `audio-display=no` startup option above is the primary guard.
fn current_video_is_albumart(mpv: &Mpv) -> bool {
    mpv.get_property::<bool>("current-tracks/video/albumart")
        .unwrap_or(false)
}

/// Applies default volume/speed after construction.
pub(crate) fn apply_defaults(mpv: &Mpv) -> Result<(), EngineError> {
    set_volume(mpv, DEFAULT_VOLUME)?;
    set_speed(mpv, DEFAULT_PLAYBACK_SPEED)?;
    set_muted(mpv, false)?;
    Ok(())
}

pub(crate) fn load(
    mpv: &Mpv,
    source: &MediaSource,
    cancel: &AtomicBool,
) -> Result<MediaItem, EngineError> {
    let path_or_url = match source {
        MediaSource::File(path) => {
            ensure_local_file(path)?;
            path.to_string_lossy().into_owned()
        }
        MediaSource::Url(url) => url.clone(),
    };

    // Drop stale events from a previous file before starting a new load.
    drain_events_quiet(mpv);

    let load_timeout = match source {
        MediaSource::Url(_) => LOAD_WAIT_TIMEOUT_URL,
        MediaSource::File(_) => LOAD_WAIT_TIMEOUT_FILE,
    };

    debug!(target = %path_or_url, ?load_timeout, "mpv loadfile");
    mpv.command("loadfile", &[&path_or_url, "replace"])
        .map_err(|error| EngineError::LoadFailed(format!("loadfile failed: {error}")))?;

    wait_until_file_ready(mpv, load_timeout, cancel)?;

    // Pause after load so behavior matches MockEngine (load does not auto-play).
    set_paused(mpv, true)?;

    let mut media = match source {
        MediaSource::File(path) => MediaItem::from_file_path(path.clone()),
        MediaSource::Url(url) => MediaItem {
            id: url.as_str().into(),
            source: source.clone(),
            title: source.display_label(),
            duration: None,
            thumbnail: None,
        },
    };

    if let Some(duration) = read_duration(mpv) {
        media.duration = Some(duration);
    }

    info!(title = %media.title, duration = ?media.duration, "mpv media loaded");
    Ok(media)
}

fn ensure_local_file(path: &Path) -> Result<(), EngineError> {
    if path.is_file() {
        return Ok(());
    }
    Err(EngineError::LoadFailed(format!(
        "media file not found: {}",
        path.display()
    )))
}

/// Blocks until libmpv reports the replacement file is ready, or fails/times out.
fn wait_until_file_ready(
    mpv: &Mpv,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<(), EngineError> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Acquire) {
            abort_in_flight_load(mpv);
            return Err(EngineError::LoadFailed("load canceled".into()));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            // Abort the in-flight load so a hung URL/file does not keep running
            // after we already returned LoadFailed to the UI thread.
            abort_in_flight_load(mpv);
            return Err(EngineError::LoadFailed(
                "timed out waiting for media to load".into(),
            ));
        }

        let timeout_secs = remaining.as_secs_f64().clamp(0.01, 0.25);
        match mpv.wait_event(timeout_secs) {
            // Keep waiting: a stale duration from the previous file must not be
            // mistaken for the new file being ready.
            None => {}
            Some(Ok(Event::FileLoaded)) => return Ok(()),
            Some(Ok(Event::EndFile(reason))) if reason == mpv_end_file_reason::Error => {
                return Err(EngineError::LoadFailed(
                    "mpv failed while opening media".into(),
                ));
            }
            Some(Ok(Event::Shutdown)) => {
                return Err(EngineError::LoadFailed("mpv shut down during load".into()));
            }
            Some(Ok(_)) => {}
            Some(Err(error)) => {
                return Err(EngineError::LoadFailed(format!(
                    "mpv event error during load: {error}"
                )));
            }
        }
    }
}

fn abort_in_flight_load(mpv: &Mpv) {
    if let Err(error) = mpv.command("stop", &[]) {
        warn!(%error, "failed to stop mpv after load timeout");
    }
    drain_events_quiet(mpv);
}

fn drain_events_quiet(mpv: &Mpv) {
    while mpv.wait_event(0.0).is_some() {}
}

pub(crate) fn play(mpv: &Mpv) -> Result<(), EngineError> {
    set_paused(mpv, false)
}

pub(crate) fn pause(mpv: &Mpv) -> Result<(), EngineError> {
    set_paused(mpv, true)
}

/// Stops playback while keeping the current file loaded (matches [`crate::MockEngine`]).
pub(crate) fn stop(mpv: &Mpv) -> Result<(), EngineError> {
    set_paused(mpv, true)?;
    seek(mpv, Duration::ZERO)?;
    Ok(())
}

/// Unloads the playlist so the engine owns no media (Idle).
pub(crate) fn clear_media(mpv: &Mpv) -> Result<(), EngineError> {
    mpv.command("playlist-clear", &[])
        .map_err(|error| map_mpv_error("playlist-clear", error))?;
    // `stop` after clear is best-effort: some builds error when nothing is loaded.
    let _ = mpv.command("stop", &[]);
    Ok(())
}

pub(crate) fn seek(mpv: &Mpv, position: Duration) -> Result<(), EngineError> {
    let seconds = position.as_secs_f64();
    let target = format!("{seconds:.3}");
    // Always exact: libmpv flushes decoders and decodes to the target.
    // Intermediate frames before the target are not shown when
    // `hr-seek-framedrop=yes` (see create_mpv). Do not use keyframe-only seeks
    // for scrubbing — that would desync the progress UI from the painted frame.
    mpv.command("seek", &[&target, "absolute+exact"])
        .map_err(|error| map_mpv_error("seek", error))?;
    Ok(())
}

pub(crate) fn set_volume(mpv: &Mpv, volume: f32) -> Result<(), EngineError> {
    if !(MIN_VOLUME..=MAX_VOLUME).contains(&volume) {
        return Err(EngineError::InvalidVolume(format!(
            "volume {volume} is outside {MIN_VOLUME}..={MAX_VOLUME}"
        )));
    }
    let percent = f64::from(volume) * 100.0;
    mpv.set_property("volume", percent)
        .map_err(|error| map_mpv_error("set volume", error))?;
    Ok(())
}

pub(crate) fn set_speed(mpv: &Mpv, speed: f64) -> Result<(), EngineError> {
    if !(MIN_PLAYBACK_SPEED..=MAX_PLAYBACK_SPEED).contains(&speed) {
        return Err(EngineError::InvalidSpeed(format!(
            "speed {speed} is outside {MIN_PLAYBACK_SPEED}..={MAX_PLAYBACK_SPEED}"
        )));
    }
    mpv.set_property("speed", speed)
        .map_err(|error| map_mpv_error("set speed", error))?;
    Ok(())
}

pub(crate) fn set_muted(mpv: &Mpv, muted: bool) -> Result<(), EngineError> {
    mpv.set_property("mute", muted)
        .map_err(|error| map_mpv_error("set mute", error))?;
    Ok(())
}

fn set_paused(mpv: &Mpv, paused: bool) -> Result<(), EngineError> {
    mpv.set_property("pause", paused)
        .map_err(|error| map_mpv_error("set pause", error))?;
    Ok(())
}

pub(crate) fn read_paused(mpv: &Mpv) -> bool {
    mpv.get_property::<bool>("pause").unwrap_or(true)
}

pub(crate) fn read_position(mpv: &Mpv) -> Duration {
    let seconds = mpv.get_property::<f64>("time-pos").unwrap_or(0.0);
    duration_from_secs(seconds)
}

pub(crate) fn read_duration(mpv: &Mpv) -> Option<Duration> {
    let seconds = mpv.get_property::<f64>("duration").ok()?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return None;
    }
    Some(duration_from_secs(seconds))
}

pub(crate) fn read_volume(mpv: &Mpv) -> f32 {
    let percent = mpv.get_property::<f64>("volume").unwrap_or(80.0);
    ((percent / 100.0) as f32).clamp(MIN_VOLUME, MAX_VOLUME)
}

pub(crate) fn read_speed(mpv: &Mpv) -> f64 {
    mpv.get_property::<f64>("speed")
        .unwrap_or(DEFAULT_PLAYBACK_SPEED)
}

pub(crate) fn read_muted(mpv: &Mpv) -> bool {
    mpv.get_property::<bool>("mute").unwrap_or(false)
}

pub(crate) fn duration_from_secs(seconds: f64) -> Duration {
    if !seconds.is_finite() || seconds < 0.0 {
        return Duration::ZERO;
    }
    Duration::from_secs_f64(seconds)
}

pub(crate) fn property_f64(change: &PropertyData<'_>) -> Option<f64> {
    match change {
        PropertyData::Double(value) => Some(*value),
        PropertyData::Int64(value) => Some(*value as f64),
        PropertyData::Str(text) => text.parse().ok(),
        _ => {
            warn!(?change, "unsupported property payload for f64");
            None
        }
    }
}

pub(crate) fn property_bool(change: &PropertyData<'_>) -> Option<bool> {
    match change {
        PropertyData::Flag(value) => Some(*value),
        PropertyData::Str(text) => match *text {
            "yes" | "true" | "1" => Some(true),
            "no" | "false" | "0" => Some(false),
            _ => None,
        },
        PropertyData::Int64(value) => Some(*value != 0),
        _ => None,
    }
}
