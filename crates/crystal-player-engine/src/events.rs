//! Events emitted by a media engine.

use crystal_player_domain::{MediaItem, PlaybackState};
use std::time::Duration;

use crate::EngineError;

/// Events produced by the media engine for application/UI consumption.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// Media finished loading and is ready.
    MediaLoaded(MediaItem),
    /// Playback lifecycle state changed.
    PlaybackStateChanged(PlaybackState),
    /// Current playback position changed.
    PositionChanged(Duration),
    /// Known media duration changed.
    DurationChanged(Duration),
    /// Volume changed.
    VolumeChanged(f32),
    /// Playback speed changed.
    SpeedChanged(f64),
    /// Mute state changed.
    MutedChanged(bool),
    /// Video frame size changed.
    VideoSizeChanged {
        /// Frame width in pixels.
        width: u32,
        /// Frame height in pixels.
        height: u32,
    },
    /// Playback reached the end.
    PlaybackFinished,
    /// An engine error occurred.
    Error(EngineError),
}
