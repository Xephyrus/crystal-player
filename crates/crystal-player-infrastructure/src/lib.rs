//! Infrastructure adapters for Crystal Player.
//!
//! Phase 3.3 wired cover-art resolution; Phase 4 adds the SQLite media
//! library/history repositories and the recursive audio scanner. FFmpeg-based
//! probing and video-frame covers continue to land in later phases.

pub mod cache;
pub mod database;
pub mod filesystem;
pub mod metadata;
pub mod platform;
pub mod repositories;
pub mod scanner;

pub use filesystem::{
    absolute_library_path, is_filesystem_root, is_under_library_root, normalize_library_path,
    normalize_library_path_str,
};
pub use metadata::resolve_cover_path;
pub use repositories::SqliteMediaLibrary;
pub use scanner::{
    has_audio_extension, has_openable_media_extension, has_video_extension, is_non_media_extension,
    probe_local_audio,
};
