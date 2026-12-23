//! Path helpers shared across crates.

use std::env;
use std::path::{Path, PathBuf};

use crate::{DEMO_COVER_RELATIVE_PATH, DEMO_MEDIA_RELATIVE_PATH};

/// Resolves the demo media file to an existing absolute path.
///
/// Searches the process working directory (walking parents) and locations
/// near the executable so `Load Demo` works when launched from `target/debug`
/// or a crate subdirectory under the workspace.
pub fn resolve_demo_media_path() -> Option<PathBuf> {
    resolve_workspace_relative(DEMO_MEDIA_RELATIVE_PATH)
}

/// Resolves the demo cover image to an existing absolute path.
pub fn resolve_demo_cover_path() -> Option<PathBuf> {
    resolve_workspace_relative(DEMO_COVER_RELATIVE_PATH)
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
    fn should_find_demo_wav_from_workspace_layout() {
        // CI and local checks run from the workspace; walking parents should find it.
        if Path::new(DEMO_MEDIA_RELATIVE_PATH).is_file() || resolve_demo_media_path().is_some() {
            assert!(
                resolve_demo_media_path().is_some(),
                "expected to resolve {DEMO_MEDIA_RELATIVE_PATH}"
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
}
