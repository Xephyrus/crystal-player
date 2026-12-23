//! Media metadata helpers (cover art resolution for Phase 3.3).
//!
//! Sidecar images and embedded audio pictures are supported. Full FFmpeg
//! probing / video-frame covers remain deferred to a later phase.

use crystal_player_common::CONFIG_DIR_NAME;
use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, PictureType};
use lofty::probe::Probe;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tracing::debug;

const SIDECAR_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
];

const STEM_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];

/// Resolves an on-disk cover image for the given media file, if available.
///
/// Lookup order:
/// 1. Sidecar files next to the media (`cover.*`, `folder.*`, or same stem).
/// 2. Embedded pictures extracted via `lofty` into the app cover cache.
pub fn resolve_cover_path(media_path: &Path) -> Option<PathBuf> {
    if !media_path.is_file() {
        return None;
    }

    if let Some(sidecar) = find_sidecar_cover(media_path) {
        debug!(path = %sidecar.display(), "resolved sidecar cover");
        return Some(sidecar);
    }

    match extract_embedded_cover(media_path) {
        Some(path) => {
            debug!(path = %path.display(), "resolved embedded cover cache");
            Some(path)
        }
        None => {
            debug!(path = %media_path.display(), "no cover art found");
            None
        }
    }
}

fn find_sidecar_cover(media_path: &Path) -> Option<PathBuf> {
    let parent = media_path.parent()?;

    for name in SIDECAR_NAMES {
        let candidate = parent.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    let stem = media_path.file_stem()?.to_str()?;
    for ext in STEM_EXTENSIONS {
        let candidate = parent.join(format!("{stem}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

fn extract_embedded_cover(media_path: &Path) -> Option<PathBuf> {
    let tagged = Probe::open(media_path).ok()?.read().ok()?;

    let pictures: Vec<_> = tagged
        .primary_tag()
        .into_iter()
        .chain(tagged.tags().iter())
        .flat_map(|tag| tag.pictures().iter())
        .cloned()
        .collect();
    let picture = pictures
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .cloned()
        .or_else(|| pictures.first().cloned())?;

    let data = picture.data();
    if data.is_empty() {
        return None;
    }

    let ext = match picture.mime_type() {
        Some(MimeType::Jpeg) => "jpg",
        Some(MimeType::Png) => "png",
        Some(MimeType::Gif) => "gif",
        Some(MimeType::Bmp) => "bmp",
        Some(MimeType::Tiff) => "tiff",
        _ => "img",
    };

    let cache_dir = cover_cache_dir()?;
    fs::create_dir_all(&cache_dir).ok()?;

    let file_name = format!("{}.{}", cover_cache_key(media_path)?, ext);
    let out_path = cache_dir.join(file_name);
    if out_path.is_file() {
        return Some(out_path);
    }

    fs::write(&out_path, data).ok()?;
    Some(out_path)
}

fn cover_cache_dir() -> Option<PathBuf> {
    let base = app_data_dir()?;
    Some(base.join("covers"))
}

fn app_data_dir() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return Some(PathBuf::from(appdata).join(CONFIG_DIR_NAME));
    }
    if cfg!(target_os = "macos") {
        if let Ok(home) = std::env::var("HOME") {
            return Some(
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join(CONFIG_DIR_NAME),
            );
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return Some(PathBuf::from(xdg).join(CONFIG_DIR_NAME));
    }
    if let Ok(home) = std::env::var("HOME") {
        return Some(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(CONFIG_DIR_NAME),
        );
    }
    None
}

/// Stable cache key from canonical path + size + mtime (not `DefaultHasher`).
fn cover_cache_key(media_path: &Path) -> Option<String> {
    let canonical = fs::canonicalize(media_path).unwrap_or_else(|_| media_path.to_path_buf());
    let meta = fs::metadata(&canonical).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let fingerprint = format!(
        "{}|{}|{}",
        canonical.to_string_lossy(),
        meta.len(),
        modified
    );
    Some(format!("{:016x}", fnv1a64(fingerprint.as_bytes())))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x00000100000001b3;
    let mut hash = OFFSET;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn should_resolve_sidecar_cover_named_cover_png() {
        let dir =
            std::env::temp_dir().join(format!("crystal-player-cover-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");

        let media = dir.join("track.wav");
        let cover = dir.join("cover.png");
        fs::write(&media, b"fake-wav").expect("media");
        fs::write(&cover, b"fake-png").expect("cover");

        let resolved = resolve_cover_path(&media).expect("sidecar");
        assert_eq!(resolved, cover);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_resolve_same_stem_sidecar() {
        let dir =
            std::env::temp_dir().join(format!("crystal-player-stem-cover-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");

        let media = dir.join("song.mp3");
        let cover = dir.join("song.jpg");
        let mut media_file = fs::File::create(&media).expect("media");
        media_file.write_all(b"x").expect("write");
        fs::write(&cover, b"jpg").expect("cover");

        let resolved = resolve_cover_path(&media).expect("stem sidecar");
        assert_eq!(resolved, cover);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_build_stable_cover_cache_key() {
        let dir =
            std::env::temp_dir().join(format!("crystal-player-cache-key-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        let media = dir.join("a.wav");
        fs::write(&media, b"data").expect("write");

        let key1 = cover_cache_key(&media).expect("key");
        let key2 = cover_cache_key(&media).expect("key again");
        assert_eq!(key1, key2);
        assert_eq!(key1.len(), 16);

        let _ = fs::remove_dir_all(&dir);
    }
}
