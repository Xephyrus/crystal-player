//! Domain models and business rules for Crystal Player.
//!
//! This crate must not depend on GPUI, SQLite, or libmpv.

pub mod error;
pub mod library;
pub mod media;
pub mod playback;

pub use error::DomainError;
pub use library::{
    LibraryError, LibraryMedia, LocalMediaMetadata, MediaFingerprint, MediaLibrary, MediaScanner,
    NullLocalMediaMetadata, NullMediaScanner, PlaybackHistoryEntry, PlaybackProgress, ScanPhase,
    ScanProgress, ScanReport, ScannedMedia, SessionQueue, SessionQueueEntry, SessionQueueLane,
};
pub use media::{MediaId, MediaItem, MediaSource, MediaTrack, MediaTrackKind};
pub use playback::{PlaybackQueue, PlaybackState, QueueError};
