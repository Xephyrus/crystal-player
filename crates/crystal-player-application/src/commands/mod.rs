//! Application command types.

use crystal_player_engine::EngineError;
use thiserror::Error;

/// Playback-oriented commands issued by the UI shell.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackCommand {
    /// Start or resume playback.
    Play,
    /// Pause playback.
    Pause,
    /// Stop playback.
    Stop,
    /// Toggle between play and pause.
    TogglePlayPause,
    /// Set absolute volume.
    SetVolume(f32),
    /// Set mute state.
    SetMuted(bool),
    /// Load a built-in demo media source into the mock engine.
    LoadDemo,
}

/// Errors returned while handling playback commands.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlaybackCommandError {
    /// No media is available for the requested command.
    #[error("no media is loaded")]
    NoMedia,
    /// The underlying engine rejected the command.
    #[error(transparent)]
    Engine(#[from] EngineError),
}
