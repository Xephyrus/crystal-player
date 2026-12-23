//! Read-only playback snapshot for UI consumption.

use crystal_player_domain::{MediaItem, PlaybackState};
use std::time::Duration;

/// Immutable view of playback state used by the presentation layer.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshot {
    /// Current lifecycle state.
    pub state: PlaybackState,
    /// Currently loaded media, if any.
    pub current_media: Option<MediaItem>,
    /// Playback position.
    pub position: Duration,
    /// Known duration.
    pub duration: Option<Duration>,
    /// Volume in `0.0..=1.0`.
    pub volume: f32,
    /// Playback speed multiplier.
    pub speed: f64,
    /// Whether audio is muted.
    pub is_muted: bool,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            state: PlaybackState::Idle,
            current_media: None,
            position: Duration::ZERO,
            duration: None,
            volume: crystal_player_common::DEFAULT_VOLUME,
            speed: crystal_player_common::DEFAULT_PLAYBACK_SPEED,
            is_muted: false,
        }
    }
}

impl PlaybackSnapshot {
    /// Returns whether playback is active.
    pub fn is_playing(&self) -> bool {
        self.state.is_playing()
    }

    /// Returns a title suitable for the control bar.
    pub fn title(&self) -> &str {
        self.current_media
            .as_ref()
            .map(|media| media.title.as_str())
            .unwrap_or("No media")
    }
}
