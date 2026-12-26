//! Media engine trait definition.

use crystal_player_domain::{MediaItem, MediaSource, MediaTrack, PlaybackState};
use std::path::Path;
use std::time::Duration;

use crate::{EngineError, VideoTarget};

/// Unified playback engine interface.
///
/// Concrete backends (libmpv, mock, etc.) implement this trait so that
/// application and UI layers never depend on a specific media stack.
pub trait MediaEngine: Send {
    /// Loads a media source without necessarily starting playback.
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError>;

    /// Starts loading a media source without blocking when the backend supports
    /// asynchronous completion; poll with `poll_load`.
    fn begin_load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        self.load(source)
    }

    /// Returns a completed result for an async load, if any.
    fn poll_load(&mut self) -> Option<Result<(), EngineError>> {
        None
    }

    /// Whether an async load is still in flight.
    fn has_pending_load(&self) -> bool {
        false
    }

    /// Best-effort cancellation of an in-flight async load.
    fn cancel_load(&mut self) {}

    /// Starts or resumes playback.
    fn play(&mut self) -> Result<(), EngineError>;

    /// Pauses playback.
    fn pause(&mut self) -> Result<(), EngineError>;

    /// Stops playback and resets position to the start when possible.
    fn stop(&mut self) -> Result<(), EngineError>;

    /// Unloads media and returns to [`PlaybackState::Idle`].
    ///
    /// Used when a cancelled or abandoned load must not leave the engine owning
    /// media the application never committed to the queue / sticky overlay.
    fn clear_media(&mut self) -> Result<(), EngineError>;

    /// Seeks to an absolute position.
    fn seek(&mut self, position: Duration) -> Result<(), EngineError>;

    /// Sets volume in the range `0.0..=1.0`.
    fn set_volume(&mut self, volume: f32) -> Result<(), EngineError>;

    /// Sets playback speed multiplier.
    fn set_speed(&mut self, speed: f64) -> Result<(), EngineError>;

    /// Sets mute state.
    fn set_muted(&mut self, muted: bool) -> Result<(), EngineError>;

    /// Returns the current playback position.
    fn get_position(&self) -> Duration;

    /// Returns the known duration, if available.
    fn get_duration(&self) -> Option<Duration>;

    /// Returns the current lifecycle state.
    fn get_state(&self) -> PlaybackState;

    /// Returns the current volume.
    fn get_volume(&self) -> f32;

    /// Returns the current playback speed.
    fn get_speed(&self) -> f64;

    /// Returns whether audio is muted.
    fn is_muted(&self) -> bool;

    /// Returns the currently loaded media item, if any.
    ///
    /// Owned so threaded backends can return a snapshot without extending
    /// a mutex guard lifetime across the UI thread.
    fn current_media(&self) -> Option<MediaItem>;

    /// Advances time-based mock/runtime bookkeeping before reading state.
    ///
    /// Real backends may no-op; mock engines use this to finalize Ended.
    fn poll(&mut self) {}

    /// Takes a pending asynchronous engine error for UI display, if any.
    fn take_runtime_error(&mut self) -> Option<String> {
        None
    }

    /// Binds or clears the native video embed target (Windows HWND via `wid`).
    ///
    /// Default is a no-op so mock / headless engines stay audio-only.
    fn set_video_target(&mut self, _target: Option<VideoTarget>) -> Result<(), EngineError> {
        Ok(())
    }

    /// Starts binding/clearing the native video target without blocking when
    /// the backend supports asynchronous completion.
    fn begin_set_video_target(&mut self, target: Option<VideoTarget>) -> Result<(), EngineError> {
        self.set_video_target(target)
    }

    /// Returns a completed result for an async video target update, if any.
    fn poll_video_target(&mut self) -> Option<Result<(), EngineError>> {
        None
    }

    /// Whether an async video target update is still in flight.
    fn has_pending_video_target(&self) -> bool {
        false
    }

    /// Last known decoded video frame size, if a video track is present.
    fn video_size(&self) -> Option<(u32, u32)> {
        None
    }

    /// Whether the current media has an active / selected video track.
    ///
    /// May be true before decoded frame size (`dwidth`/`dheight`) is known so
    /// the UI can attach an embed target without a chicken-egg.
    fn has_video_track(&self) -> bool {
        self.video_size().is_some_and(|(w, h)| w > 0 && h > 0)
    }

    /// Audio and subtitle tracks reported for the loaded media.
    fn tracks(&self) -> Vec<MediaTrack> {
        Vec::new()
    }

    /// Selects an audio track by engine track id.
    fn select_audio_track(&mut self, _track_id: i64) -> Result<(), EngineError> {
        Err(EngineError::InvalidState(
            "audio track selection is not supported".into(),
        ))
    }

    /// Selects a subtitle track by id, or passes `None` to turn subtitles off.
    fn select_subtitle_track(&mut self, _track_id: Option<i64>) -> Result<(), EngineError> {
        Err(EngineError::InvalidState(
            "subtitle track selection is not supported".into(),
        ))
    }

    /// Adds an external subtitle file and selects it when supported.
    fn add_subtitle_file(&mut self, _path: &Path) -> Result<(), EngineError> {
        Err(EngineError::InvalidState(
            "external subtitles are not supported".into(),
        ))
    }

    /// Saves the current decoded video frame to `path` as PNG when supported.
    fn save_video_frame(&mut self, _path: &Path) -> Result<(), EngineError> {
        Err(EngineError::InvalidState(
            "video frame capture is not supported".into(),
        ))
    }
}
