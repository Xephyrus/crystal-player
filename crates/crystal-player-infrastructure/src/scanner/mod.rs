//! Recursive local audio library scanning with lofty metadata probing.

use crate::metadata::resolve_cover_path;
use crystal_player_domain::{ScanReport, ScannedMedia};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::fs;
use std::path::{Path, PathBuf};

const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "m4a", "m4b", "mp4", "aac", "ogg", "opus", "wma", "aiff", "aif", "ape",
    "mka", "webm",
];
const MAX_ERRORS: usize = 10;

/// Recursively scans `root` for audio files and extracts basic metadata.
///
/// Files are filtered by known audio container extensions as a cheap first
/// pass and must then probe successfully with `lofty`; extension alone never
/// decides inclusion. Scanning is synchronous — callers must run it off the UI
/// thread.
pub fn scan_media_folder(root: &Path) -> ScanReport {
    let mut report = ScanReport::default();
    if !root.is_dir() {
        push_error(
            &mut report,
            format!("scan root is not a directory: {}", root.display()),
        );
        return report;
    }

    let mut candidates = Vec::new();
    collect_audio_candidates(root, &mut candidates, &mut report);
    candidates.sort();

    for path in candidates {
        report.scanned_files += 1;
        match probe_audio_file(&path) {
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
            push_error(report, format!("could not read {}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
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

fn has_audio_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|extension| AUDIO_EXTENSIONS.contains(&extension.as_str()))
}

fn probe_audio_file(path: &Path) -> Option<ScannedMedia> {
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
        source_path: path.to_path_buf(),
        title,
        artist,
        album,
        duration,
        thumbnail: resolve_cover_path(path),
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

    const SAMPLE_WAV: &[u8] = include_bytes!("../../../../resources/demo/sample.wav");

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "crystal-player-scanner-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn should_scan_audio_files_recursively_and_skip_non_audio() {
        let dir = temp_dir("recursive");
        let nested = dir.join("album");
        fs::create_dir_all(&nested).expect("create fixture dirs");
        fs::write(nested.join("My Track.wav"), SAMPLE_WAV).expect("write audio fixture");
        fs::write(dir.join("notes.txt"), b"not audio").expect("write non-audio fixture");

        let report = scan_media_folder(&dir);
        assert!(
            report.errors.is_empty(),
            "unexpected errors: {:?}",
            report.errors
        );
        assert_eq!(report.scanned_files, 1);
        assert_eq!(report.skipped_files, 0);
        assert_eq!(report.items.len(), 1);
        let item = &report.items[0];
        assert_eq!(item.source_path, nested.join("My Track.wav"));
        assert_eq!(item.title, "My Track");
        assert!(item.duration.is_some_and(|d| d > Duration::ZERO));
        assert!(item.thumbnail.is_none() || item.thumbnail.as_ref().is_some_and(|p| p.is_file()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_report_missing_scan_root() {
        let dir = temp_dir("missing");
        let report = scan_media_folder(&dir.join("does-not-exist"));
        assert!(report.items.is_empty());
        assert_eq!(report.scanned_files, 0);
        assert_eq!(report.errors.len(), 1);
        assert!(report.errors[0].contains("not a directory"));
    }
}
