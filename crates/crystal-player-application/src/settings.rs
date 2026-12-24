//! User-facing preferences (locale, appearance, advance modes).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crystal_player_common::SETTINGS_FILE_NAME;
use crystal_player_infrastructure::platform::app_data_dir;

/// UI language for chrome strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiLocale {
    /// Simplified Chinese (default).
    #[default]
    Zh,
    /// English.
    En,
}

/// Shell color appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiAppearance {
    /// App default: the existing dark token set (preferred startup choice).
    #[default]
    Default,
    /// Explicit dark tokens (same palette as [`Self::Default`]).
    Dark,
    /// Simple light tokens.
    Light,
    /// Follow the OS / window appearance.
    System,
}

/// What to do when the current item ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackAdvanceMode {
    /// Play the next queue item in order.
    #[default]
    Auto,
    /// Stop at the end of the current item.
    Manual,
    /// Pick a random other queue item.
    Shuffle,
}

/// Persisted application preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub locale: UiLocale,
    pub appearance: UiAppearance,
    /// Unified end-of-item advance policy (audio and video queues share this).
    #[serde(default)]
    pub advance_mode: PlaybackAdvanceMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            locale: UiLocale::Zh,
            appearance: UiAppearance::Default,
            advance_mode: PlaybackAdvanceMode::Auto,
        }
    }
}

impl AppSettings {
    /// Loads settings from the user config dir, or defaults if missing/invalid.
    pub fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Writes settings to disk (best-effort).
    pub fn save(&self) -> Result<(), String> {
        let path = settings_path().ok_or_else(|| "config directory unavailable".to_owned())?;
        self.save_to(&path)
    }

    /// Writes settings to an explicit path; split out so persistence failures
    /// can be tested without touching the real user config directory.
    fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, raw).map_err(|e| format!("{}: {e}", path.display()))
    }
}

fn settings_path() -> Option<PathBuf> {
    Some(app_data_dir()?.join(SETTINGS_FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_round_trip_settings_and_default_missing_advance_mode() {
        let settings = AppSettings {
            locale: UiLocale::En,
            appearance: UiAppearance::System,
            advance_mode: PlaybackAdvanceMode::Shuffle,
        };
        let raw = toml::to_string(&settings).expect("serialize settings");
        let parsed: AppSettings = toml::from_str(&raw).expect("parse settings");
        assert_eq!(parsed, settings);

        // Settings written before advance_mode existed must not fail to load.
        let legacy: AppSettings = toml::from_str("locale = \"en\"\nappearance = \"light\"\n")
            .expect("parse legacy settings");
        assert_eq!(legacy.locale, UiLocale::En);
        assert_eq!(legacy.appearance, UiAppearance::Light);
        assert_eq!(legacy.advance_mode, PlaybackAdvanceMode::Auto);
    }

    #[test]
    fn should_report_settings_write_failure_with_target_path() {
        let dir = std::env::temp_dir().join(format!(
            "crystal-player-settings-failure-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");

        // Passing a directory as the file target makes fs::write fail.
        let error = AppSettings::default()
            .save_to(&dir)
            .expect_err("writing settings to a directory must fail");
        assert!(error.contains("settings-failure-test"), "error: {error}");

        let _ = fs::remove_dir_all(&dir);
    }
}
