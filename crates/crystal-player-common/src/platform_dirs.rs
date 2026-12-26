//! Per-user platform directories derived from environment variables.
//!
//! Kept free of I/O beyond env reads so application settings and scan roots
//! do not need the infrastructure crate.

use crate::CONFIG_DIR_NAME;
use std::env;
use std::path::PathBuf;

/// Returns the per-user application data directory.
///
/// Windows: `%APPDATA%\crystal-player`; macOS:
/// `~/Library/Application Support/crystal-player`; Linux/other:
/// `$XDG_DATA_HOME/crystal-player` or `~/.local/share/crystal-player`.
pub fn app_data_dir() -> Option<PathBuf> {
    if let Ok(appdata) = env::var("APPDATA") {
        if !appdata.is_empty() {
            return Some(PathBuf::from(appdata).join(CONFIG_DIR_NAME));
        }
    }
    if cfg!(target_os = "macos") {
        if let Ok(home) = env::var("HOME") {
            return Some(
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join(CONFIG_DIR_NAME),
            );
        }
    }
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join(CONFIG_DIR_NAME));
        }
    }
    env::var("HOME")
        .ok()
        .filter(|home| !home.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(CONFIG_DIR_NAME)
        })
}

/// Returns the conventional per-user Music folder for library scanning.
pub fn default_music_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        return env::var_os("USERPROFILE")
            .filter(|profile| !profile.is_empty())
            .map(|profile| PathBuf::from(profile).join("Music"));
    }
    if let Ok(xdg) = env::var("XDG_MUSIC_DIR") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg));
        }
    }
    env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join("Music"))
}
