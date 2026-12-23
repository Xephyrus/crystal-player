//! Engine error types.

use thiserror::Error;

/// Errors produced by media engine operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// Engine initialization failed.
    #[error("failed to initialize media engine: {0}")]
    Initialization(String),

    /// Media could not be loaded.
    #[error("failed to load media: {0}")]
    LoadFailed(String),

    /// A playback control operation failed.
    #[error("playback operation failed: {0}")]
    PlaybackFailed(String),

    /// The requested operation is invalid in the current state.
    #[error("invalid engine state: {0}")]
    InvalidState(String),

    /// The provided volume is out of range.
    #[error("invalid volume: {0}")]
    InvalidVolume(String),

    /// The provided speed is out of range.
    #[error("invalid speed: {0}")]
    InvalidSpeed(String),
}
