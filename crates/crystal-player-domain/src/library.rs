//! Media library and playback-history models and ports.

use crate::media::MediaItem;
use std::path::{Path, PathBuf};
use std::time::Duration;
use thiserror::Error;

/// A media file stored in the local library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryMedia {
    /// Stable library row identifier.
    pub id: i64,
    /// Absolute or workspace-local source path.
    pub source_path: PathBuf,
    /// Display title (tag title or file stem).
    pub title: String,
    /// Optional artist tag.
    pub artist: Option<String>,
    /// Optional album tag.
    pub album: Option<String>,
    /// Known media duration.
    pub duration: Option<Duration>,
    /// Optional cached/sidecar cover path.
    pub thumbnail: Option<PathBuf>,
    /// UTC Unix milliseconds when the row was first added.
    pub added_at_ms: i64,
    /// UTC Unix milliseconds when the row was last refreshed.
    pub updated_at_ms: i64,
}

impl LibraryMedia {
    /// Converts the library row into the engine-facing media item.
    pub fn to_media_item(&self) -> MediaItem {
        let mut item = MediaItem::from_file_path(&self.source_path);
        item.title = self.title.clone();
        item.duration = self.duration;
        item.thumbnail = self.thumbnail.clone();
        item
    }
}

/// A scanned candidate ready to be upserted into the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedMedia {
    /// Source path on disk.
    pub source_path: PathBuf,
    /// Display title.
    pub title: String,
    /// Optional artist tag.
    pub artist: Option<String>,
    /// Optional album tag.
    pub album: Option<String>,
    /// Probed duration.
    pub duration: Option<Duration>,
    /// Optional cover path (resolved during scanning).
    pub thumbnail: Option<PathBuf>,
    /// On-disk file size in bytes (fingerprint for incremental rescans).
    pub file_size_bytes: Option<u64>,
    /// On-disk modified time as UTC Unix milliseconds.
    pub mtime_ms: Option<i64>,
}

/// Stored on-disk fingerprint used to skip unchanged files during rescans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFingerprint {
    /// Source path on disk.
    pub source_path: PathBuf,
    /// On-disk file size in bytes, when known.
    pub file_size_bytes: Option<u64>,
    /// On-disk modified time as UTC Unix milliseconds, when known.
    pub mtime_ms: Option<i64>,
}

/// Result of one folder scan (before or alongside persistence).
///
/// `inventory_complete` defaults to `false` so callers must not prune until the
/// scanner confirms the folder walk finished without gaps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanReport {
    /// Number of audio-extension files attempted.
    pub scanned_files: usize,
    /// Number of files that could not be probed.
    pub skipped_files: usize,
    /// Files skipped because size/mtime matched an existing library fingerprint.
    pub unchanged_files: usize,
    /// Every audio-extension path found under the scan root (for prune).
    pub seen_paths: Vec<PathBuf>,
    /// Probed media items that need upsert (new or changed).
    pub items: Vec<ScannedMedia>,
    /// Human-readable errors, limited by the scanner.
    pub errors: Vec<String>,
    /// Whether directory enumeration finished without gaps.
    ///
    /// When `false`, callers must not prune: `seen_paths` may omit files that
    /// still exist under unreadable subtrees. Defaults to `false`.
    pub inventory_complete: bool,
}

/// Last known playback position for a local media file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackHistoryEntry {
    /// Stable history row identifier.
    pub id: i64,
    /// Source path on disk.
    pub source_path: PathBuf,
    /// Display title recorded with the progress.
    pub title: String,
    /// Last saved playback position.
    pub position: Duration,
    /// Known duration when saved.
    pub duration: Option<Duration>,
    /// UTC Unix milliseconds of the last save.
    pub last_played_at_ms: i64,
}

/// Progress payload written by the application when playback pauses/stops/switches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackProgress {
    /// Source path on disk, or URL string stored as a path-like key.
    pub source_path: PathBuf,
    /// Display title at save time.
    pub title: String,
    /// Playback position.
    pub position: Duration,
    /// Known duration when saved.
    pub duration: Option<Duration>,
}

/// Playback queue lane recorded for a persisted session entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionQueueLane {
    /// Audio queue lane.
    Audio,
    /// Video queue lane (including engine-detected video in unusual containers).
    Video,
}

/// One entry in the persisted session playback queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionQueueEntry {
    /// File or URL source.
    pub source: crate::media::MediaSource,
    /// Display title.
    pub title: String,
    /// Explicit lane saved by the app. `None` marks a legacy row; restore then
    /// falls back to extension classification for that row.
    pub lane: Option<SessionQueueLane>,
}

/// Persisted in-memory queue snapshot for restart restore.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionQueue {
    /// Ordered queue entries.
    pub entries: Vec<SessionQueueEntry>,
    /// Selected index when the session was saved.
    pub current_index: Option<usize>,
}

/// Errors produced by library persistence and scanning.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LibraryError {
    /// The library or a requested scan root is not available.
    #[error("media library is unavailable: {0}")]
    Unavailable(String),
    /// SQLite or filesystem persistence failed.
    #[error("media library storage error: {0}")]
    Storage(String),
    /// A library/history row was not found.
    #[error("media library item not found: {0}")]
    NotFound(i64),
    /// The local source file was deleted or moved; the library row was removed.
    #[error("media file no longer exists: {}", .0.display())]
    MissingFile(PathBuf),
}

/// Persistence port for the local media library and playback history.
///
/// Implementations must be safe to share across the UI and scanner threads
/// (for example by guarding an internal SQLite connection with a mutex).
pub trait MediaLibrary: Send + Sync {
    /// Lists the library ordered by title.
    fn list_library(&self) -> Result<Vec<LibraryMedia>, LibraryError>;
    /// Lists the latest playback history entries, most recent first.
    fn list_history(&self) -> Result<Vec<PlaybackHistoryEntry>, LibraryError>;
    /// Looks up a single library item by row id.
    fn get_library_item(&self, id: i64) -> Result<Option<LibraryMedia>, LibraryError>;
    /// Looks up a single history entry by row id.
    fn get_history_entry(&self, id: i64) -> Result<Option<PlaybackHistoryEntry>, LibraryError>;
    /// Looks up a library item by source path.
    fn find_media_by_path(&self, source_path: &Path) -> Result<Option<LibraryMedia>, LibraryError>;
    /// Lists favorited library items ordered by title.
    fn list_favorites(&self) -> Result<Vec<LibraryMedia>, LibraryError>;
    /// Adds or removes a library item from favorites.
    fn set_favorite(&self, media_id: i64, is_favorite: bool) -> Result<(), LibraryError>;
    /// Inserts or refreshes scanned media rows and returns how many items were written.
    fn upsert_scanned_media(&self, items: &[ScannedMedia]) -> Result<usize, LibraryError>;
    /// Updates only the cached cover/frame thumbnail path of an existing row.
    ///
    /// Used by the background thumbnail backfill without re-probing metadata
    /// (which would erase a known duration for video containers).
    fn update_thumbnail_path(
        &self,
        source_path: &Path,
        thumbnail: Option<&Path>,
    ) -> Result<(), LibraryError>;
    /// Removes one library row by normalized source path (missing-file cleanup).
    fn remove_media_by_path(&self, source_path: &Path) -> Result<bool, LibraryError>;
    /// Lists stored file fingerprints for media rows under `root` (inclusive prefix).
    ///
    /// Missing fingerprint columns are returned as `None` so the scanner re-probes
    /// those rows.
    fn list_fingerprints_under(&self, root: &Path) -> Result<Vec<MediaFingerprint>, LibraryError>;
    /// Deletes media rows under `root` whose paths are not in `present_paths`.
    ///
    /// Returns how many rows were removed. Favorite rows cascade via FK.
    fn prune_missing_under(
        &self,
        root: &Path,
        present_paths: &[PathBuf],
    ) -> Result<usize, LibraryError>;
    /// Records (or updates) the last known playback progress for a source path.
    fn record_progress(&self, progress: &PlaybackProgress) -> Result<(), LibraryError>;
    /// Deletes one history row by id (also clears its resume position).
    fn delete_history_entry(&self, id: i64) -> Result<bool, LibraryError>;
    /// Deletes every playback history row.
    fn clear_history(&self) -> Result<usize, LibraryError>;
    /// Returns the saved position for a source path, if any.
    fn resume_position(&self, source_path: &Path) -> Result<Option<Duration>, LibraryError>;
    /// Lists every saved resume position keyed by source path (URL keys included).
    fn list_resume_positions(&self) -> Result<Vec<(PathBuf, Duration)>, LibraryError>;
    /// Replaces the persisted session queue snapshot.
    fn save_session_queue(&self, queue: &SessionQueue) -> Result<(), LibraryError>;
    /// Loads the last persisted session queue (empty when none).
    fn load_session_queue(&self) -> Result<SessionQueue, LibraryError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_build_media_item_with_library_metadata() {
        let media = LibraryMedia {
            id: 7,
            source_path: PathBuf::from("F:/media/track.wav"),
            title: "Friendly Title".into(),
            artist: Some("Artist".into()),
            album: Some("Album".into()),
            duration: Some(Duration::from_secs(42)),
            thumbnail: Some(PathBuf::from("F:/media/cover.png")),
            added_at_ms: 1,
            updated_at_ms: 2,
        };

        let item = media.to_media_item();
        assert_eq!(item.title, "Friendly Title");
        assert_eq!(item.duration, Some(Duration::from_secs(42)));
        assert_eq!(item.thumbnail, Some(PathBuf::from("F:/media/cover.png")));
        assert_eq!(item.source, crate::MediaSource::File(media.source_path));
    }
}
