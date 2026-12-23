//! Infrastructure adapters for Crystal Player.
//!
//! Phase 3.3 wires cover-art resolution. SQLite, scanner, and broader
//! metadata probing continue to land in later phases.

pub mod cache;
pub mod database;
pub mod filesystem;
pub mod metadata;
pub mod platform;
pub mod repositories;
pub mod scanner;

pub use metadata::resolve_cover_path;
