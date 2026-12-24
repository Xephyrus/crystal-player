//! Recursive local audio library scanning with lofty metadata probing.

use crate::filesystem::normalize_library_path;
use crate::metadata::resolve_cover_path;
use crystal_player_domain::{ScanReport, ScannedMedia};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "m4a", "m4b", "mp4", "aac", "ogg", "opus", "wma", "aiff", "aif", "ape",
    "mka", "webm",
];
/// Common video containers accepted by Open Files (engine still validates).
/// Library folder scans remain audio-only via [`has_audio_extension`].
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

/// Recursively scans `root` for audio files and extracts basic metadata.
///
/// Files are filtered by known audio container extensions as a cheap first
/// pass and must then probe successfully with `lofty`; extension alone never
/// decides inclusion. When `fingerprints` contains a matching size/mtime for a
/// candidate path key ([`normalize_library_path`]), probing is skipped and the
/// file is counted as unchanged. Scanning is synchronous — callers must run it
/// off the UI thread.
pub fn scan_media_folder(root: &Path, fingerprints: &HashMap<String, (u64, i64)>) -> ScanReport {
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
    collect_audio_candidates(root, &mut candidates, &mut report);
    candidates.sort();

    for path in candidates {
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

        match probe_audio_file(&path, &path_key, size, mtime_ms) {
            Some(item) => report.items.push(item),
            None => {
                report.skipped_files += 1;
                push_error(
                    &mut report,
                    format!("could not read audio metadata: {}", path.display()),
                );
            }
        }
    }
    report
}

fn collect_audio_candidates(dir: &Path, out: &mut Vec<PathBuf>, report: &mut ScanReport) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            report.inventory_complete = false;
            push_error(report, format!("could not read {}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries {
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
            collect_audio_candidates(&path, out, report);
        } else if file_type.is_file() && has_audio_extension(&path) {
            out.push(path);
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
mod tests {
    use super::*;
    use std::time::Duration;

    /// Reads the bundled demo through the project's normal path resolver instead
    /// of embedding the repository layout into a compile-time relative path.
    fn sample_wav() -> Vec<u8> {
        let path = crystal_player_common::resolve_demo_media_path()
            .expect("demo WAV should resolve from the workspace");
        fs::read(path).expect("read demo WAV fixture")
    }

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "crystal-player-scanner-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn should_recognize_openable_audio_and_video_extensions() {
        assert!(has_audio_extension(Path::new("a.wav")));
        assert!(has_video_extension(Path::new("clip.MKV")));
        assert!(has_openable_media_extension(Path::new("movie.mp4")));
        assert!(has_openable_media_extension(Path::new("song.flac")));
        assert!(!has_openable_media_extension(Path::new("notes.txt")));
        assert!(!has_video_extension(Path::new("song.flac")));
        assert!(is_non_media_extension(Path::new("notes.TXT")));
        assert!(!is_non_media_extension(Path::new("movie.3gp")));
        assert!(!is_non_media_extension(Path::new("video.ts")));
    }

    #[test]
    fn should_scan_audio_files_recursively_and_skip_non_audio() {
        let dir = temp_dir("recursive");
        let nested = dir.join("album");
        fs::create_dir_all(&nested).expect("create fixture dirs");
        fs::write(nested.join("My Track.wav"), sample_wav()).expect("write audio fixture");
        fs::write(dir.join("notes.txt"), b"not audio").expect("write non-audio fixture");

        let report = scan_media_folder(&dir, &HashMap::new());
        assert!(
            report.errors.is_empty(),
            "unexpected errors: {:?}",
            report.errors
        );
        assert!(report.inventory_complete);
        assert_eq!(report.scanned_files, 1);
        assert_eq!(report.skipped_files, 0);
        assert_eq!(report.unchanged_files, 0);
        assert_eq!(report.items.len(), 1);
        let expected = PathBuf::from(normalize_library_path(&nested.join("My Track.wav")));
        assert_eq!(report.seen_paths, vec![expected.clone()]);
        let item = &report.items[0];
        assert_eq!(item.source_path, expected);
        assert_eq!(item.title, "My Track");
        assert!(item.duration.is_some_and(|d| d > Duration::ZERO));
        assert!(item.file_size_bytes.is_some_and(|size| size > 0));
        assert!(item.mtime_ms.is_some_and(|mtime| mtime > 0));
        assert!(item.thumbnail.is_none() || item.thumbnail.as_ref().is_some_and(|p| p.is_file()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_skip_unchanged_files_matching_fingerprints() {
        let dir = temp_dir("unchanged");
        fs::create_dir_all(&dir).expect("create fixture dir");
        let path = dir.join("cached.wav");
        fs::write(&path, sample_wav()).expect("write audio fixture");
        let (size, mtime_ms) = read_file_fingerprint(&path).expect("fingerprint");

        let mut fingerprints = HashMap::new();
        fingerprints.insert(normalize_library_path(&path), (size, mtime_ms));

        let report = scan_media_folder(&dir, &fingerprints);
        assert!(
            report.errors.is_empty(),
            "unexpected errors: {:?}",
            report.errors
        );
        assert_eq!(report.scanned_files, 1);
        assert_eq!(report.unchanged_files, 1);
        assert!(report.items.is_empty());
        assert_eq!(
            report.seen_paths,
            vec![PathBuf::from(normalize_library_path(&path))]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_match_fingerprints_across_separator_case_variants() {
        let dir = temp_dir("path-key");
        fs::create_dir_all(&dir).expect("create fixture dir");
        let path = dir.join("Track.wav");
        fs::write(&path, sample_wav()).expect("write audio fixture");
        let (size, mtime_ms) = read_file_fingerprint(&path).expect("fingerprint");

        // Simulate a DB key that used different separators / casing than the walk.
        let mut alternate = path.to_string_lossy().replace('/', "\\");
        #[cfg(windows)]
        {
            alternate = alternate.to_ascii_uppercase();
        }
        let mut fingerprints = HashMap::new();
        fingerprints.insert(
            normalize_library_path_str_for_test(&alternate),
            (size, mtime_ms),
        );

        let report = scan_media_folder(&dir, &fingerprints);
        assert_eq!(report.unchanged_files, 1);
        assert!(report.items.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    fn normalize_library_path_str_for_test(path: &str) -> String {
        crate::filesystem::normalize_library_path_str(path)
    }

    #[test]
    fn should_reprobe_when_fingerprint_mismatches() {
        let dir = temp_dir("changed");
        fs::create_dir_all(&dir).expect("create fixture dir");
        let path = dir.join("changed.wav");
        fs::write(&path, sample_wav()).expect("write audio fixture");
        let (size, mtime_ms) = read_file_fingerprint(&path).expect("fingerprint");

        let mut fingerprints = HashMap::new();
        fingerprints.insert(
            normalize_library_path(&path),
            (size.saturating_add(1), mtime_ms),
        );

        let report = scan_media_folder(&dir, &fingerprints);
        assert_eq!(report.unchanged_files, 0);
        assert_eq!(report.items.len(), 1);
        assert_eq!(
            report.items[0].source_path,
            PathBuf::from(normalize_library_path(&path))
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_report_missing_scan_root() {
        let dir = temp_dir("missing");
        let report = scan_media_folder(&dir.join("does-not-exist"), &HashMap::new());
        assert!(report.items.is_empty());
        assert_eq!(report.scanned_files, 0);
        assert!(!report.inventory_complete);
        assert_eq!(report.errors.len(), 1);
        assert!(report.errors[0].contains("not a directory"));
    }

    #[test]
    fn should_mark_inventory_incomplete_when_subdirectory_unreadable() {
        let dir = temp_dir("unreadable-subdir");
        let locked = dir.join("locked");
        fs::create_dir_all(&locked).expect("create locked dir");
        fs::write(locked.join("hidden.wav"), sample_wav()).expect("write hidden audio");
        fs::write(dir.join("visible.wav"), sample_wav()).expect("write visible audio");

        // Best-effort: deny directory listing. On platforms where this is a
        // no-op, the assertion below is skipped rather than failing CI.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))
                .expect("lock subdirectory");
        }
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("icacls")
                .args([
                    locked.to_str().expect("utf-8 path"),
                    "/deny",
                    "*S-1-1-0:(OI)(CI)(R)",
                ])
                .status();
        }

        let report = scan_media_folder(&dir, &HashMap::new());

        #[cfg(unix)]
        {
            let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o755));
            assert!(
                !report.inventory_complete,
                "expected incomplete inventory, errors={:?}",
                report.errors
            );
            assert!(
                report
                    .seen_paths
                    .iter()
                    .any(|path| { path.file_name().is_some_and(|name| name == "visible.wav") })
            );
            assert!(
                !report
                    .seen_paths
                    .iter()
                    .any(|path| { path.file_name().is_some_and(|name| name == "hidden.wav") })
            );
        }
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("icacls")
                .args([
                    locked.to_str().expect("utf-8 path"),
                    "/remove:d",
                    "*S-1-1-0",
                ])
                .status();
            if !report.inventory_complete {
                assert!(
                    report
                        .seen_paths
                        .iter()
                        .any(|path| { path.file_name().is_some_and(|name| name == "visible.wav") })
                );
                assert!(
                    !report
                        .seen_paths
                        .iter()
                        .any(|path| { path.file_name().is_some_and(|name| name == "hidden.wav") })
                );
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fingerprint_helper_reads_size_and_mtime() {
        let dir = temp_dir("meta");
        fs::create_dir_all(&dir).expect("create fixture dir");
        let path = dir.join("meta.wav");
        let sample = sample_wav();
        fs::write(&path, &sample).expect("write audio fixture");
        let (size, mtime_ms) = read_file_fingerprint(&path).expect("fingerprint");
        assert_eq!(size, sample.len() as u64);
        assert!(mtime_ms > 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
