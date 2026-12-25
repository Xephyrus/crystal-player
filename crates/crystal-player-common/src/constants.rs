//! Shared playback and application identity constants.

/// Default playback volume in the range `0.0..=1.0`.
pub const DEFAULT_VOLUME: f32 = 0.8;

/// Maximum playback volume.
pub const MAX_VOLUME: f32 = 1.0;

/// Minimum playback volume.
pub const MIN_VOLUME: f32 = 0.0;

/// Default playback speed multiplier.
pub const DEFAULT_PLAYBACK_SPEED: f64 = 1.0;

/// Minimum allowed playback speed multiplier.
pub const MIN_PLAYBACK_SPEED: f64 = 0.25;

/// Maximum allowed playback speed multiplier.
pub const MAX_PLAYBACK_SPEED: f64 = 4.0;

/// UI / shortcut speed presets (within [`MIN_PLAYBACK_SPEED`]..=[`MAX_PLAYBACK_SPEED`]).
pub const PLAYBACK_SPEED_PRESETS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

/// Returns the next (or previous) preset relative to `current`.
///
/// When `current` is not exactly on a preset, picks the nearest preset as the
/// base, then steps forward or backward with wrap-around.
pub fn cycle_playback_speed(current: f64, forward: bool) -> f64 {
    let presets = PLAYBACK_SPEED_PRESETS;
    if presets.is_empty() {
        return DEFAULT_PLAYBACK_SPEED;
    }

    let index = presets
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let da = (*a - current).abs();
            let db = (*b - current).abs();
            da.partial_cmp(&db).unwrap_or(core::cmp::Ordering::Less)
        })
        .map(|(i, _)| i)
        .unwrap_or(0);

    let next = if forward {
        (index + 1) % presets.len()
    } else if index == 0 {
        presets.len() - 1
    } else {
        index - 1
    };
    presets[next]
}

/// Product display name (logs / identity; UI chrome uses Chinese via `crystal-player-ui::i18n`).
pub const APP_NAME: &str = "Crystal Player";
/// Application package version shown in About / diagnostics.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Application window title shown in the OS title bar.
pub const APP_WINDOW_TITLE: &str = "水晶播放器";

/// Brand logo path relative to the workspace / process working directory.
pub const BRAND_LOGO_RELATIVE_PATH: &str = "resources/images/logo.png";

/// Windows application icon (embedded into the exe via `crystal-player-app` build.rs).
pub const APP_ICON_RELATIVE_PATH: &str = "resources/icons/app.ico";

/// User settings file name under the config directory.
pub const SETTINGS_FILE_NAME: &str = "settings.toml";

/// Reverse-DNS application identifier.
pub const APP_ID: &str = "com.crystalplayer.app";

/// Per-user config / data directory name under the OS app data root.
pub const CONFIG_DIR_NAME: &str = "crystal-player";

/// SQLite database file name stored under the config directory.
pub const DATABASE_FILE_NAME: &str = "crystal_player.db";

/// Optional local demo copy used by local fixture scans and offline Open Files.
/// The in-app Load Demo action streams [`DEMO_MEDIA_URL`] instead.
pub const DEMO_MEDIA_RELATIVE_PATH: &str = "resources/audio/Sia-Unstoppable.mp3";

/// Canonical hosted demo audio used by the in-app Load Demo action.
pub const DEMO_MEDIA_URL: &str = "https://xephyrus.github.io/audio/Sia-Unstoppable.mp3";

/// Offline / CI fallback when the preferred demo MP3 is not present.
pub const DEMO_MEDIA_FALLBACK_RELATIVE_PATH: &str = "resources/demo/sample.wav";

/// Optimized transparent PNG placeholders generated from logo.png / sound.png.
pub const VIDEO_PLACEHOLDER_RELATIVE_PATH: &str = "resources/images/thumb-video.png";
/// Optimized audio placeholder (also used as the demo cover).
pub const AUDIO_PLACEHOLDER_RELATIVE_PATH: &str = "resources/images/thumb-audio.png";
/// Default audio cover art (optimized PNG under `resources/images/`).
pub const DEMO_COVER_RELATIVE_PATH: &str = AUDIO_PLACEHOLDER_RELATIVE_PATH;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_cycle_playback_speed_forward_and_backward() {
        assert!((cycle_playback_speed(1.0, true) - 1.25).abs() < f64::EPSILON);
        assert!((cycle_playback_speed(1.0, false) - 0.75).abs() < f64::EPSILON);
        assert!((cycle_playback_speed(2.0, true) - 0.5).abs() < f64::EPSILON);
        assert!((cycle_playback_speed(0.5, false) - 2.0).abs() < f64::EPSILON);
    }
}
