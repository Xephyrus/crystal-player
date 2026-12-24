//! About / diagnostics / data-directory helpers for the desktop shell.

use crystal_player_common::{APP_NAME, APP_VERSION, DATABASE_FILE_NAME, SETTINGS_FILE_NAME};
use crystal_player_infrastructure::platform::app_data_dir;
use std::path::PathBuf;

/// Read-only runtime information shown in Settings and copied for support.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDiagnostics {
    /// Application display name.
    pub app_name: &'static str,
    /// Cargo package version.
    pub version: &'static str,
    /// Operating system family reported by the build target.
    pub platform: &'static str,
    /// Per-user application data directory.
    pub data_dir: PathBuf,
    /// SQLite media-library database path.
    pub database_path: PathBuf,
    /// User settings TOML path.
    pub settings_path: PathBuf,
}

impl AppDiagnostics {
    /// Multi-line plain-text diagnostics suitable for the clipboard.
    pub fn as_text(&self) -> String {
        format!(
            "{} {}\nplatform: {}\ndata_dir: {}\ndatabase: {}\nsettings: {}",
            self.app_name,
            self.version,
            self.platform,
            self.data_dir.display(),
            self.database_path.display(),
            self.settings_path.display()
        )
    }
}

/// Returns the per-user application data directory, when available.
pub fn app_data_directory() -> Option<PathBuf> {
    app_data_dir()
}

/// Collects version, platform, and data-location information for the Settings
/// diagnostics panel. Pure filesystem path computation (no database opens).
pub fn app_diagnostics() -> AppDiagnostics {
    let data_dir = app_data_dir().unwrap_or_default();
    AppDiagnostics {
        app_name: APP_NAME,
        version: APP_VERSION,
        platform: std::env::consts::OS,
        database_path: data_dir.join(DATABASE_FILE_NAME),
        settings_path: data_dir.join(SETTINGS_FILE_NAME),
        data_dir,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_render_version_platform_and_data_paths() {
        let diagnostics = app_diagnostics();
        let text = diagnostics.as_text();
        assert!(text.contains(APP_NAME));
        assert!(text.contains(APP_VERSION));
        assert!(text.contains(std::env::consts::OS));
        assert!(text.contains("data_dir:"));
        assert!(text.contains("database:"));
        assert!(text.contains("settings:"));
        assert!(diagnostics.database_path.ends_with(DATABASE_FILE_NAME));
        assert!(diagnostics.settings_path.ends_with(SETTINGS_FILE_NAME));
    }
}
