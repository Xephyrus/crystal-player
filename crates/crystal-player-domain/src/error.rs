//! Domain-level error types.

use thiserror::Error;

/// Errors that originate from domain rules or validation.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// The requested media item could not be found.
    #[error("media not found: {0}")]
    MediaNotFound(String),

    /// The provided volume is outside the allowed range.
    #[error("invalid volume: {0}")]
    InvalidVolume(String),

    /// The provided playback speed is outside the allowed range.
    #[error("invalid playback speed: {0}")]
    InvalidSpeed(String),

    /// A domain invariant was violated.
    #[error("domain rule violated: {0}")]
    RuleViolated(String),
}
