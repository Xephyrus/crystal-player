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

pub use metadata::resolve_cover_path;
pub use repositories::SqliteMediaLibrary;
