//! Infrastructure adapters for Crystal Player.
//!
//! Cover-art resolution (sidecar / embedded / ffmpeg video frames), SQLite
//! media library/history repositories, and the recursive audio scanner.

pub mod cache;
pub mod database;
pub mod filesystem;
pub mod metadata;
pub mod platform;
pub mod ports;
pub mod repositories;
pub mod scanner;

pub use filesystem::{
    absolute_library_path, is_filesystem_root, is_under_library_root, normalize_library_path,
    normalize_library_path_str,
};
pub use metadata::{prepare_video_capture_cover_path, resolve_cover_path};
pub use ports::{FsLocalMediaMetadata, FsMediaScanner};
pub use repositories::SqliteMediaLibrary;
pub use scanner::{
    ScanPhase, ScanProgress, has_audio_extension, has_openable_media_extension,
    has_video_extension, is_non_media_extension, probe_local_audio, probe_local_media,
    scan_media_folder_with_progress,
};
