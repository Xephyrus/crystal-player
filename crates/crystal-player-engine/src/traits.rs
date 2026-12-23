//! Media engine trait definition.

use crystal_player_domain::{MediaItem, MediaSource, PlaybackState};
use std::time::Duration;

use crate::EngineError;

/// Unified playback engine interface.
///
/// Concrete backends (libmpv, mock, etc.) implement this trait so that
/// application and UI layers never depend on a specific media stack.
pub trait MediaEngine: Send {
    /// Loads a media source without necessarily starting playback.
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError>;

    /// Starts or resumes playback.
    fn play(&mut self) -> Result<(), EngineError>;

    /// Pauses playback.
    fn pause(&mut self) -> Result<(), EngineError>;

    /// Stops playback and resets position to the start when possible.
    fn stop(&mut self) -> Result<(), EngineError>;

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
}
