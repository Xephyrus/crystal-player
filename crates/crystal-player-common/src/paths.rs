//! Path helpers shared across crates.

use std::env;
use std::path::{Path, PathBuf};

use crate::{
    AUDIO_PLACEHOLDER_RELATIVE_PATH, BRAND_LOGO_RELATIVE_PATH, DEMO_COVER_RELATIVE_PATH,
    DEMO_MEDIA_FALLBACK_RELATIVE_PATH, DEMO_MEDIA_RELATIVE_PATH, VIDEO_PLACEHOLDER_RELATIVE_PATH,
};

/// Resolves a local demo fixture / optional offline copy to an existing path.
///
/// The in-app `Load Demo` action streams `DEMO_MEDIA_URL`; this local resolver
/// is used by DemoFolder scans, tests, and offline Open Files. It prefers
/// `resources/audio/Sia-Unstoppable.mp3` (fetched outside git), then falls back
/// to the committed `resources/demo/sample.wav`.
/// Searches the process working directory (walking parents) and locations
/// near the executable so `Load Demo` works when launched from `target/debug`
/// or a crate subdirectory under the workspace.
pub fn resolve_demo_media_path() -> Option<PathBuf> {
    resolve_workspace_relative(DEMO_MEDIA_RELATIVE_PATH).or_else(resolve_demo_media_fallback_path)
}

/// Resolves the small committed WAV used by scanner / CI fixtures.
pub fn resolve_demo_media_fallback_path() -> Option<PathBuf> {
    resolve_workspace_relative(DEMO_MEDIA_FALLBACK_RELATIVE_PATH)
}

/// Resolves the demo cover image to an existing absolute path.
pub fn resolve_demo_cover_path() -> Option<PathBuf> {
    resolve_workspace_relative(DEMO_COVER_RELATIVE_PATH)
}

/// Resolves the optimized transparent PNG placeholder for audio thumbnails.
pub fn resolve_audio_placeholder_path() -> Option<PathBuf> {
    resolve_workspace_relative(AUDIO_PLACEHOLDER_RELATIVE_PATH)
}

/// Resolves the optimized transparent PNG placeholder for video thumbnails.
pub fn resolve_video_placeholder_path() -> Option<PathBuf> {
    resolve_workspace_relative(VIDEO_PLACEHOLDER_RELATIVE_PATH)
}

/// Resolves the brand logo image used in the sidebar chrome.
pub fn resolve_brand_logo_path() -> Option<PathBuf> {
    resolve_workspace_relative(BRAND_LOGO_RELATIVE_PATH)
}

fn resolve_workspace_relative(relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    let mut candidates = Vec::new();

    if let Ok(cwd) = env::current_dir() {
        let mut dir = cwd;
        for _ in 0..8 {
            candidates.push(dir.join(relative));
            if !dir.pop() {
                break;
            }
        }
    }

    if let Ok(exe) = env::current_exe() {
        let mut dir = exe.parent().map(Path::to_path_buf);
        for _ in 0..6 {
            let Some(current) = dir else {
                break;
            };
            candidates.push(current.join(relative));
            dir = current.parent().map(Path::to_path_buf);
        }
    }

    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_find_demo_media_from_workspace_layout() {
        // CI uses the wav fallback; local may use the preferred MP3.
        if Path::new(DEMO_MEDIA_RELATIVE_PATH).is_file()
            || Path::new(DEMO_MEDIA_FALLBACK_RELATIVE_PATH).is_file()
            || resolve_demo_media_path().is_some()
        {
            assert!(
                resolve_demo_media_path().is_some(),
                "expected to resolve demo media or fallback"
            );
        }
    }

    #[test]
    fn should_find_demo_cover_when_present() {
        if Path::new(DEMO_COVER_RELATIVE_PATH).is_file() {
            assert!(
                resolve_demo_cover_path().is_some(),
                "expected to resolve {DEMO_COVER_RELATIVE_PATH}"
            );
        }
    }

    #[test]
    fn should_find_brand_logo_when_present() {
        if Path::new(BRAND_LOGO_RELATIVE_PATH).is_file() {
            assert!(
                resolve_brand_logo_path().is_some(),
                "expected to resolve {BRAND_LOGO_RELATIVE_PATH}"
            );
        }
    }
}
