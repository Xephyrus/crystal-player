//! Playback lifecycle state.

use serde::{Deserialize, Serialize};

/// High-level playback lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaybackState {
    /// No media is loaded.
    #[default]
    Idle,
    /// Media is being loaded.
    Loading,
    /// Media is actively playing.
    Playing,
    /// Playback is paused.
    Paused,
    /// Playback is buffering.
    Buffering,
    /// A seek operation is in progress.
    Seeking,
    /// Playback was stopped explicitly.
    Stopped,
    /// Playback reached the end of the media.
    Ended,
    /// Playback failed.
    Error,
}

impl PlaybackState {
    /// Returns whether media is currently audible/visible as playing.
    pub fn is_playing(self) -> bool {
        matches!(self, Self::Playing)
    }

    /// Returns whether the engine is in a transitional state.
    pub fn is_busy(self) -> bool {
        matches!(self, Self::Loading | Self::Buffering | Self::Seeking)
    }

    /// Returns a stable English label suitable for UI chrome.
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Loading => "Loading",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Buffering => "Buffering",
            Self::Seeking => "Seeking",
            Self::Stopped => "Stopped",
            Self::Ended => "Ended",
            Self::Error => "Error",
        }
    }
}
