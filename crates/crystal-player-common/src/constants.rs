//! Shared playback and application identity constants.

/// Default playback volume in the range `0.0..=1.0`.
pub const DEFAULT_VOLUME: f32 = 0.8;

/// Maximum playback volume.
pub const MAX_VOLUME: f32 = 1.0;

/// Minimum playback volume.
pub const MIN_VOLUME: f32 = 0.0;

/// Default playback speed multiplier.
pub const DEFAULT_PLAYBACK_SPEED: f64 = 1.0;

/// Product display name.
pub const APP_NAME: &str = "Crystal Player";

/// Application window title.
pub const APP_WINDOW_TITLE: &str = "Crystal Player";

/// Reverse-DNS application identifier.
pub const APP_ID: &str = "com.crystalplayer.app";

/// Per-user config / data directory name under the OS app data root.
pub const CONFIG_DIR_NAME: &str = "crystal-player";

/// SQLite database file name stored under the config directory.
pub const DATABASE_FILE_NAME: &str = "crystal_player.db";

/// Demo media path relative to the workspace / process working directory.
///
/// Place a local audio file here for `LoadDemo` with the real mpv backend.
pub const DEMO_MEDIA_RELATIVE_PATH: &str = "resources/demo/sample.wav";
