//! Infrastructure adapters for Crystal Player.
//!
//! Phase 1 only provides module placeholders. Concrete SQLite, scanner,
//! and metadata implementations land in later phases.

pub mod cache;
pub mod database;
pub mod filesystem;
pub mod metadata;
pub mod platform;
pub mod repositories;
pub mod scanner;
