//! Platform-specific directory helpers.
//!
//! Env-only app-data / music paths live in `crystal-player-common` so the
//! application layer can resolve settings and scan roots without this crate.
//! Re-export here for adapters (database, cover cache) that already depend on
//! infrastructure.

#[cfg(target_os = "windows")]
pub mod windows_thumbnail;

pub use crystal_player_common::{app_data_dir, default_music_dir};
