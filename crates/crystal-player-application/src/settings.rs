//! User-facing preferences (locale, appearance, advance modes).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crystal_player_common::{
    DEFAULT_PLAYBACK_SPEED, DEFAULT_VOLUME, MAX_PLAYBACK_SPEED, MAX_VOLUME, MIN_PLAYBACK_SPEED,
    MIN_VOLUME, SETTINGS_FILE_NAME,
};
use crystal_player_infrastructure::platform::app_data_dir;

use crate::state::NavigationSection;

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
    /// Replay the queue from the first item after the last item ends.
    Loop,
}

/// Persisted window geometry in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowGeometry {
    fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 320.0
            && self.height >= 240.0
    }
}

/// Persisted application preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub locale: UiLocale,
    pub appearance: UiAppearance,
    /// Unified end-of-item advance policy (audio and video queues share this).
    #[serde(default)]
    pub advance_mode: PlaybackAdvanceMode,
    /// Last applied output volume (`0.0..=1.0`).
    #[serde(default = "default_volume")]
    pub volume: f32,
    /// Last muted state.
    #[serde(default)]
    pub is_muted: bool,
    /// Last playback speed multiplier.
    #[serde(default = "default_playback_speed")]
    pub playback_speed: f64,
    /// Last selected navigation section.
    #[serde(default)]
    pub last_section: NavigationSection,
    /// Last non-maximized window geometry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_geometry: Option<WindowGeometry>,
    /// Whether the window was maximized when last saved.
    #[serde(default)]
    pub window_maximized: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            locale: UiLocale::Zh,
            appearance: UiAppearance::Default,
            advance_mode: PlaybackAdvanceMode::Auto,
            volume: DEFAULT_VOLUME,
            is_muted: false,
            playback_speed: DEFAULT_PLAYBACK_SPEED,
            last_section: NavigationSection::Home,
            window_geometry: None,
            window_maximized: false,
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
            Ok(raw) => toml::from_str::<Self>(&raw)
                .unwrap_or_default()
                .normalized(),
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
        let normalized = self.clone().normalized();
        let raw = toml::to_string_pretty(&normalized).map_err(|e| e.to_string())?;
        fs::write(path, raw).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn normalized(mut self) -> Self {
        if !self.volume.is_finite() {
            self.volume = DEFAULT_VOLUME;
        } else {
            self.volume = self.volume.clamp(MIN_VOLUME, MAX_VOLUME);
        }
        if !self.playback_speed.is_finite() {
            self.playback_speed = DEFAULT_PLAYBACK_SPEED;
        } else {
            self.playback_speed = self
                .playback_speed
                .clamp(MIN_PLAYBACK_SPEED, MAX_PLAYBACK_SPEED);
        }
        self.window_geometry = self.window_geometry.filter(|geometry| geometry.is_valid());
        self
    }
}

fn default_volume() -> f32 {
    DEFAULT_VOLUME
}

fn default_playback_speed() -> f64 {
    DEFAULT_PLAYBACK_SPEED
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
            volume: 0.42,
            is_muted: true,
            playback_speed: 1.25,
            last_section: NavigationSection::Library,
            window_geometry: Some(WindowGeometry {
                x: 120.0,
                y: 80.0,
                width: 1280.0,
                height: 720.0,
            }),
            window_maximized: true,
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
        assert_eq!(legacy.volume, DEFAULT_VOLUME);
        assert!(!legacy.is_muted);
        assert_eq!(legacy.playback_speed, DEFAULT_PLAYBACK_SPEED);
        assert_eq!(legacy.last_section, NavigationSection::Home);
        assert!(legacy.window_geometry.is_none());
        assert!(!legacy.window_maximized);
    }

    #[test]
    fn should_normalize_invalid_persisted_preferences() {
        let settings = AppSettings {
            volume: f32::NAN,
            playback_speed: f64::INFINITY,
            window_geometry: Some(WindowGeometry {
                x: f32::NAN,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            }),
            ..AppSettings::default()
        }
        .normalized();
        assert_eq!(settings.volume, DEFAULT_VOLUME);
        assert_eq!(settings.playback_speed, DEFAULT_PLAYBACK_SPEED);
        assert!(settings.window_geometry.is_none());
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
