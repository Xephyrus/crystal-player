//! Media metadata helpers (cover art resolution).
//!
//! Sidecar images, embedded audio pictures, and video-frame covers.

use lofty::file::TaggedFileExt;
use lofty::picture::{MimeType, PictureType};
use lofty::probe::Probe;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};
use tracing::debug;

use crate::platform::app_data_dir;
use crate::scanner::has_video_extension;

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
/// 3. For video files: a still frame via `ffmpeg` when available on PATH.
/// 4. Windows fallback: Explorer's Shell thumbnail provider (BMP cache).
pub fn resolve_cover_path(media_path: &Path) -> Option<PathBuf> {
    if !media_path.is_file() {
        return None;
    }

    if let Some(sidecar) = find_sidecar_cover(media_path) {
        debug!(path = %sidecar.display(), "resolved sidecar cover");
        return Some(sidecar);
    }

    if let Some(path) = extract_embedded_cover(media_path) {
        debug!(path = %path.display(), "resolved embedded cover cache");
        return Some(path);
    }

    if has_video_extension(media_path) {
        if let Some(path) = extract_video_frame_cover(media_path) {
            debug!(path = %path.display(), "resolved video frame cover");
            return Some(path);
        }
        if let Some(path) = extract_shell_video_cover(media_path) {
            debug!(path = %path.display(), "resolved Shell video thumbnail");
            return Some(path);
        }
    }

    debug!(path = %media_path.display(), "no cover art found");
    None
}

/// Probes a video duration without decoding frames.
///
/// Prefers the Windows Shell property system (works for AVI/MP4/etc. without
/// extra binaries), then falls back to parsing ffmpeg's `Duration:` banner.
pub fn probe_video_duration(media_path: &Path) -> Option<Duration> {
    if !media_path.is_file() {
        return None;
    }
    #[cfg(target_os = "windows")]
    if let Some(duration) = crate::platform::windows_thumbnail::media_duration(media_path) {
        return Some(duration);
    }
    ffmpeg_video_duration(media_path)
}

fn ffmpeg_video_duration(media_path: &Path) -> Option<Duration> {
    let ffmpeg = ffmpeg_binary()?;
    let output = Command::new(ffmpeg)
        .arg("-hide_banner")
        .arg("-i")
        .arg(media_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_ffmpeg_duration(&stderr)
}

fn parse_ffmpeg_duration(stderr: &str) -> Option<Duration> {
    let marker = "Duration: ";
    let start = stderr.find(marker)? + marker.len();
    let value = stderr.get(start..)?.split(',').next()?.trim();
    let mut parts = value.split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let minutes: u64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    let whole = hours
        .checked_mul(3600)?
        .checked_add(minutes.checked_mul(60)?)?;
    (whole > 0 || seconds > 0.0).then(|| Duration::from_secs_f64(whole as f64 + seconds))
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

/// Prefers front cover, then other common cover-like types, then first image.
fn pick_preferred_picture(pictures: &[lofty::picture::Picture]) -> Option<lofty::picture::Picture> {
    const PREFERRED: &[PictureType] = &[
        PictureType::CoverFront,
        PictureType::Other,
        PictureType::Illustration,
        PictureType::Media,
        PictureType::CoverBack,
    ];
    for preferred in PREFERRED {
        if let Some(picture) = pictures
            .iter()
            .find(|picture| picture.pic_type() == *preferred)
        {
            return Some(picture.clone());
        }
    }
    pictures.first().cloned()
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
    let picture = pick_preferred_picture(&pictures)?;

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

/// Grabs one still (~1s) via ffmpeg for queue / library thumbnails.
fn extract_video_frame_cover(media_path: &Path) -> Option<PathBuf> {
    let ffmpeg = ffmpeg_binary()?;
    let cache_dir = cover_cache_dir()?;
    fs::create_dir_all(&cache_dir).ok()?;

    let out_path = cache_dir.join(format!("{}.jpg", cover_cache_key(media_path)?));
    if out_path.is_file() {
        return Some(out_path);
    }

    // Write to a temp name then rename so a failed run never leaves a partial cache hit.
    let tmp_path = cache_dir.join(format!("{}.part.jpg", cover_cache_key(media_path)?));
    let _ = fs::remove_file(&tmp_path);

    let status = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", "1", "-i"])
        .arg(media_path)
        .args(["-frames:v", "1", "-q:v", "4", "-vf", "scale=320:-1"])
        .arg(&tmp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;

    if !status.success() || !tmp_path.is_file() {
        let _ = fs::remove_file(&tmp_path);
        // Retry from the start for very short clips.
        let status = Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
            .arg(media_path)
            .args(["-frames:v", "1", "-q:v", "4", "-vf", "scale=320:-1"])
            .arg(&tmp_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()?;
        if !status.success() || !tmp_path.is_file() {
            let _ = fs::remove_file(&tmp_path);
            return None;
        }
    }

    fs::rename(&tmp_path, &out_path).ok()?;
    Some(out_path)
}

#[cfg(target_os = "windows")]
fn extract_shell_video_cover(media_path: &Path) -> Option<PathBuf> {
    let cache_dir = cover_cache_dir()?;
    fs::create_dir_all(&cache_dir).ok()?;
    let out_path = cache_dir.join(format!("{}.shell.bmp", cover_cache_key(media_path)?));
    if out_path.is_file() {
        return Some(out_path);
    }
    crate::platform::windows_thumbnail::save_thumbnail(media_path, &out_path).then_some(out_path)
}

#[cfg(not(target_os = "windows"))]
fn extract_shell_video_cover(_media_path: &Path) -> Option<PathBuf> {
    None
}

fn ffmpeg_binary() -> Option<&'static Path> {
    static FFMPEG: OnceLock<Option<PathBuf>> = OnceLock::new();
    FFMPEG
        .get_or_init(|| {
            which_ffmpeg().inspect(|path| {
                debug!(path = %path.display(), "located ffmpeg for video covers");
            })
        })
        .as_deref()
}

fn which_ffmpeg() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("FFMPEG_PATH") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    // Prefer PATH lookup via a dry `ffmpeg -version`.
    let ok = Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .is_some_and(|status| status.success());
    if ok {
        return Some(PathBuf::from("ffmpeg"));
    }
    None
}

fn cover_cache_dir() -> Option<PathBuf> {
    let base = app_data_dir()?;
    Some(base.join("covers"))
}

/// Destination path for "save current video frame as cover". Uses the same
/// stable per-file cache key as other extracted covers, in PNG format.
pub fn prepare_video_capture_cover_path(media_path: &Path) -> Option<PathBuf> {
    let cache_dir = cover_cache_dir()?;
    fs::create_dir_all(&cache_dir).ok()?;
    let key = cover_cache_key(media_path)?;
    Some(cache_dir.join(format!("{key}.capture.png")))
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
    fn should_parse_ffmpeg_duration_banner() {
        let banner = "  Duration: 00:50:45.11, start: 0.000000, bitrate: 100 kb/s";
        assert_eq!(
            parse_ffmpeg_duration(banner),
            Some(Duration::from_secs_f64(3045.11))
        );
        assert!(parse_ffmpeg_duration("  Duration: N/A, start: 0.000000").is_none());
    }

    #[test]
    fn should_probe_configured_video_duration() {
        let Some(path) = std::env::var_os("CRYSTAL_DURATION_FIXTURE") else {
            return;
        };
        let duration = probe_video_duration(Path::new(&path)).expect("probe fixture duration");
        assert!(
            duration > Duration::from_secs(1),
            "unexpected duration for fixture: {duration:?}"
        );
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
