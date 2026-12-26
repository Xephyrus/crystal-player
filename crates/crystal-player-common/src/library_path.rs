//! Stable library path keys and root checks shared across crates.

use std::path::{Component, Path, PathBuf};

/// Normalizes a filesystem path into the stable string key used by the media library.
///
/// Rules:
/// - Separators become `/`
/// - Trailing slashes are stripped (except a drive root such as `F:/`)
/// - On Windows, the key is ASCII-lowercased so fingerprint and prune lookups
///   stay stable across case differences from the shell / picker
pub fn normalize_library_path(path: &Path) -> String {
    normalize_library_path_str(&path.to_string_lossy())
}

/// Same as [`normalize_library_path`], for already-stringified paths from SQLite.
pub fn normalize_library_path_str(path: &str) -> String {
    let mut normalized = path.replace('\\', "/");
    trim_trailing_slashes(&mut normalized);
    #[cfg(windows)]
    {
        normalized.make_ascii_lowercase();
    }
    normalized
}

/// Returns true when `path` is under `root` using normalized library path keys.
pub fn is_under_library_root(path: &str, root: &str) -> bool {
    let path = normalize_library_path_str(path);
    let root = normalize_library_path_str(root);
    if path == root {
        return true;
    }
    path.starts_with(&root) && path.as_bytes().get(root.len()) == Some(&b'/')
}

/// True for filesystem roots that are too broad to scan/prune safely
/// (for example `F:\` or `/`).
pub fn is_filesystem_root(path: &Path) -> bool {
    let components: Vec<_> = path.components().collect();
    matches!(
        components.as_slice(),
        [] | [Component::RootDir]
            | [Component::Prefix(_), Component::RootDir]
            | [Component::Prefix(_)]
    )
}

/// Best-effort absolute path for display / storage without requiring the path
/// to exist. Falls back to the input when canonicalization fails.
pub fn absolute_library_path(path: &Path) -> PathBuf {
    fs_absolute(path).unwrap_or_else(|| path.to_path_buf())
}

fn fs_absolute(path: &Path) -> Option<PathBuf> {
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    let cwd = std::env::current_dir().ok()?;
    Some(cwd.join(path))
}

fn trim_trailing_slashes(path: &mut String) {
    while path.ends_with('/') {
        if path == "/" {
            break;
        }
        // Keep Windows drive roots such as "F:/".
        if path.len() == 3 && path.as_bytes().get(1) == Some(&b':') {
            break;
        }
        path.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_normalize_separators_and_trailing_slash() {
        assert_eq!(
            normalize_library_path_str(r"F:\Music\Album\"),
            normalize_library_path_str("F:/Music/Album")
        );
    }

    #[test]
    #[cfg(windows)]
    fn should_lowercase_windows_library_paths() {
        assert_eq!(
            normalize_library_path_str(r"F:\Music\Track.WAV"),
            "f:/music/track.wav"
        );
    }

    #[test]
    fn should_detect_paths_under_root_with_mixed_separators() {
        assert!(is_under_library_root(r"F:\Music\Album\a.wav", "F:/Music"));
        assert!(!is_under_library_root(r"F:\Music2\a.wav", "F:/Music"));
    }

    #[test]
    fn should_detect_filesystem_roots() {
        assert!(is_filesystem_root(Path::new("/")));
        #[cfg(windows)]
        {
            assert!(is_filesystem_root(Path::new(r"F:\")));
            assert!(is_filesystem_root(Path::new("F:/")));
            assert!(!is_filesystem_root(Path::new(r"F:\Music")));
        }
        #[cfg(not(windows))]
        {
            assert!(!is_filesystem_root(Path::new("/home/media")));
        }
    }
}
