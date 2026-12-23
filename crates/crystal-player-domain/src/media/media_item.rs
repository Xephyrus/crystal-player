//! Media item aggregate.

use super::{MediaId, MediaSource};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// A media item known to the application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    /// Stable identifier.
    pub id: MediaId,
    /// Source used to load playback content.
    pub source: MediaSource,
    /// Human-readable title.
    pub title: String,
    /// Optional known duration.
    pub duration: Option<Duration>,
    /// Optional thumbnail path on disk.
    pub thumbnail: Option<PathBuf>,
}

impl MediaItem {
    /// Creates a media item from a local file path.
    pub fn from_file_path(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let title = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Untitled")
            .to_owned();
        let id = MediaId::new(path.to_string_lossy().into_owned());

        Self {
            id,
            source: MediaSource::File(path),
            title,
            duration: None,
            thumbnail: None,
        }
    }
}
