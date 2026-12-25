//! Recursive local audio library scanning with lofty metadata probing.

use crate::filesystem::normalize_library_path;
use crate::metadata::{probe_video_duration, resolve_cover_path};
use crystal_player_domain::{ScanReport, ScannedMedia};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Audio-only containers. Keep these disjoint from [`VIDEO_EXTENSIONS`] so
/// `probe_local_media` / library kind badges do not mis-classify video files
/// (e.g. `.mp4` / `.webm`) as audio when lofty probing fails.
const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "m4a", "m4b", "aac", "ogg", "opus", "wma", "aiff", "aif", "ape", "mka",
];
/// Common video containers accepted by Open Files and folder scans (the engine
/// still validates playability when a file is opened).
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts", "ogv",
];
/// Document/image/archive/code extensions that are clearly not playable media.
/// Used only as a fast skip for explicit Open Files selections; anything else
/// (including uncommon video containers) is handed to the engine for validation.
const NON_MEDIA_EXTENSIONS: &[&str] = &[
    "txt", "md", "json", "toml", "yaml", "yml", "xml", "html", "htm", "css", "js", "mjs", "cjs",
    "jsx", "tsx", "rs", "py", "c", "h", "cc", "cpp", "hpp", "java", "cs", "go", "sh", "bat", "cmd",
    "ps1", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "rtf", "csv", "log", "ini", "cfg",
    "conf", "nfo", "srt", "ass", "ssa", "vtt", "lrc", "jpg", "jpeg", "png", "gif", "webp", "bmp",
    "tif", "tiff", "svg", "ico", "heic", "avif", "zip", "rar", "7z", "tar", "gz", "bz2", "xz",
    "exe", "dll", "sys", "lnk", "torrent",
];
const MAX_ERRORS: usize = 10;

/// Which phase a library folder scan is currently in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanPhase {
    /// Walking directories and collecting audio/video candidates.
    Enumerating,
    /// Probing candidate files for metadata.
    Probing,
}

/// Coalescable progress snapshot emitted by a background folder scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanProgress {
    /// Current scan phase.
    pub phase: ScanPhase,
    /// Candidates found so far (or the total once probing starts).
    pub candidates: usize,
    /// Candidate files already processed while probing.
    pub processed: usize,
    /// File or directory currently being inspected.
    pub current_path: Option<PathBuf>,
}

impl Default for ScanProgress {
    fn default() -> Self {
        Self {
            phase: ScanPhase::Enumerating,
            candidates: 0,
            processed: 0,
            current_path: None,
        }
    }
}

/// Recursively scans `root` for recognized audio and video files and extracts
/// basic metadata (audio via lofty, video via stem/cover resolution).
///
/// Files are filtered by known audio container extensions as a cheap first
/// pass and must then probe successfully with `lofty`; extension alone never
/// decides inclusion. When `fingerprints` contains a matching size/mtime for a
/// candidate path key ([`normalize_library_path`]), probing is skipped and the
/// file is counted as unchanged. Scanning is synchronous — callers must run it
/// off the UI thread.
pub fn scan_media_folder(root: &Path, fingerprints: &HashMap<String, (u64, i64)>) -> ScanReport {
    scan_media_folder_with_progress(root, fingerprints, |_| {}, || false)
}

/// Scans like [`scan_media_folder`] while reporting coarse progress and
/// honoring a cooperative cancellation flag checked between filesystem entries
/// and before each metadata probe. Cancellation marks `inventory_complete` as
/// false so callers must not prune from a partial inventory.
pub fn scan_media_folder_with_progress<F, C>(
    root: &Path,
    fingerprints: &HashMap<String, (u64, i64)>,
    mut on_progress: F,
    should_cancel: C,
) -> ScanReport
where
    F: FnMut(&ScanProgress),
    C: Fn() -> bool,
{
    let mut report = ScanReport::default();
    if !root.is_dir() {
        push_error(
            &mut report,
            format!("scan root is not a directory: {}", root.display()),
        );
        return report;
    }

    report.inventory_complete = true;
    let mut candidates = Vec::new();
    collect_media_candidates(
        root,
        &mut candidates,
        &mut report,
        &mut on_progress,
        &should_cancel,
    );
    candidates.sort();
    if should_cancel() {
        report.inventory_complete = false;
        return report;
    }
    let total = candidates.len();

    for (processed, path) in candidates.into_iter().enumerate() {
        if should_cancel() {
            report.inventory_complete = false;
            return report;
        }
        on_progress(&ScanProgress {
            phase: ScanPhase::Probing,
            candidates: total,
            processed,
            current_path: Some(path.clone()),
        });
        report.scanned_files += 1;
        let path_key = normalize_library_path(&path);
        report.seen_paths.push(PathBuf::from(&path_key));

        let Some((size, mtime_ms)) = read_file_fingerprint(&path) else {
            report.skipped_files += 1;
            push_error(
                &mut report,
                format!("could not read file metadata: {}", path.display()),
            );
            continue;
        };

        if fingerprints.get(&path_key) == Some(&(size, mtime_ms)) {
            report.unchanged_files += 1;
            continue;
        }

        let item = if has_video_extension(&path) {
            probe_video_file(&path, &path_key, size, mtime_ms)
        } else {
            probe_audio_file(&path, &path_key, size, mtime_ms)
        };
        match item {
            Some(item) => report.items.push(item),
            None => {
                report.skipped_files += 1;
                push_error(
                    &mut report,
                    format!("could not read media metadata: {}", path.display()),
                );
            }
        }
    }
    on_progress(&ScanProgress {
        phase: ScanPhase::Probing,
        candidates: total,
        processed: total,
        current_path: None,
    });
    report
}

fn collect_media_candidates<F, C>(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    report: &mut ScanReport,
    on_progress: &mut F,
    should_cancel: &C,
) where
    F: FnMut(&ScanProgress),
    C: Fn() -> bool,
{
    if should_cancel() {
        report.inventory_complete = false;
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            report.inventory_complete = false;
            push_error(report, format!("could not read {}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries {
        if should_cancel() {
            report.inventory_complete = false;
            return;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                report.inventory_complete = false;
                push_error(
                    report,
                    format!("could not read entry in {}: {error}", dir.display()),
                );
                continue;
            }
        };
        let Ok(file_type) = entry.file_type() else {
            report.inventory_complete = false;
            push_error(
                report,
                format!(
                    "could not determine type for {}: {}",
                    dir.display(),
                    entry.path().display()
                ),
            );
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            // Do not follow directory symlinks here, avoiding loops.
            collect_media_candidates(&path, out, report, on_progress, should_cancel);
        } else if file_type.is_file() && has_openable_media_extension(&path) {
            out.push(path);
            on_progress(&ScanProgress {
                phase: ScanPhase::Enumerating,
                candidates: out.len(),
                processed: 0,
                current_path: out.last().cloned(),
            });
        }
    }
}

/// Returns whether `path` has a known audio-container extension.
pub fn has_audio_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|extension| AUDIO_EXTENSIONS.contains(&extension.as_str()))
}

/// Returns whether `path` has a known video-container extension.
pub fn has_video_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|extension| VIDEO_EXTENSIONS.contains(&extension.as_str()))
}

/// Returns whether Open Files should attempt to load `path` (audio or video).
pub fn has_openable_media_extension(path: &Path) -> bool {
    has_audio_extension(path) || has_video_extension(path)
}

/// Returns whether `path` has a clearly non-media extension (documents, images,
/// archives, source/config files). Open Files uses this only to skip obvious
/// non-media; unknown extensions are still attempted by the engine so uncommon
/// audio/video containers are not rejected by an allow-list.
pub fn is_non_media_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|extension| NON_MEDIA_EXTENSIONS.contains(&extension.as_str()))
}

/// Probes a single local audio file into a [`ScannedMedia`] row.
///
/// Returns `None` when the path is missing, unreadable, or not a supported
/// audio container. Intended for Open Files upserts off the UI thread.
pub fn probe_local_audio(path: &Path) -> Option<ScannedMedia> {
    if !path.is_file() || !has_audio_extension(path) {
        return None;
    }
    let path_key = normalize_library_path(path);
    let (size, mtime_ms) = read_file_fingerprint(path)?;
    probe_audio_file(path, &path_key, size, mtime_ms)
}

/// Probes a local audio or video file for library upsert / cover resolution.
///
/// Videos skip lofty and rely on stem title + [`resolve_cover_path`] (sidecar /
/// ffmpeg frame). Returns `None` for missing paths or unrecognized containers.
pub fn probe_local_media(path: &Path) -> Option<ScannedMedia> {
    if !path.is_file() {
        return None;
    }
    // Prefer the video lane for video extensions so covers/ffmpeg frames run
    // even when the container could also look like an audio file to lofty.
    if has_video_extension(path) {
        return probe_local_video(path);
    }
    if has_audio_extension(path) {
        return probe_local_audio(path);
    }
    None
}

fn probe_local_video(path: &Path) -> Option<ScannedMedia> {
    let path_key = normalize_library_path(path);
    let (size, mtime_ms) = read_file_fingerprint(path)?;
    probe_video_file(path, &path_key, size, mtime_ms)
}

fn probe_video_file(path: &Path, path_key: &str, size: u64, mtime_ms: i64) -> Option<ScannedMedia> {
    let title = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("video")
        .to_owned();
    Some(ScannedMedia {
        source_path: PathBuf::from(path_key),
        title,
        artist: None,
        album: None,
        duration: probe_video_duration(path),
        thumbnail: resolve_cover_path(path),
        file_size_bytes: Some(size),
        mtime_ms: Some(mtime_ms),
    })
}

fn read_file_fingerprint(path: &Path) -> Option<(u64, i64)> {
    let metadata = fs::metadata(path).ok()?;
    let size = metadata.len();
    let mtime_ms = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())?;
    Some((size, mtime_ms))
}

fn probe_audio_file(
    path: &Path,
    path_key: &str,
    file_size_bytes: u64,
    mtime_ms: i64,
) -> Option<ScannedMedia> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let duration = tagged.properties().duration();
    let duration = (!duration.is_zero()).then_some(duration);
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let title = tag
        .and_then(|tag| tag.title())
        .map(|title| title.trim().to_owned())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Untitled")
                .to_owned()
        });
    let artist = tag
        .and_then(|tag| tag.artist())
        .map(|artist| artist.trim().to_owned())
        .filter(|artist| !artist.is_empty());
    let album = tag
        .and_then(|tag| tag.album())
        .map(|album| album.trim().to_owned())
        .filter(|album| !album.is_empty());

    Some(ScannedMedia {
        source_path: PathBuf::from(path_key),
        title,
        artist,
        album,
        duration,
        thumbnail: resolve_cover_path(path),
        file_size_bytes: Some(file_size_bytes),
        mtime_ms: Some(mtime_ms),
    })
}

fn push_error(report: &mut ScanReport, message: String) {
    if report.errors.len() < MAX_ERRORS {
        report.errors.push(message);
    }
}

#[cfg(test)]
mod tests;
