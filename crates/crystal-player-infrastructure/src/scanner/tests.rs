use super::*;
use std::time::Duration;

/// Reads the committed WAV fixture (not the preferred off-repo MP3 demo).
fn sample_wav() -> Vec<u8> {
    let path = crystal_player_common::resolve_demo_media_fallback_path()
        .or_else(crystal_player_common::resolve_demo_media_path)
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
    assert!(has_audio_extension(Path::new("track.m4a")));
    assert!(has_video_extension(Path::new("clip.MKV")));
    // Video containers must not also count as audio — otherwise probe_local_media
    // would take the lofty lane and skip ffmpeg frame covers / video kind badges.
    assert!(!has_audio_extension(Path::new("movie.mp4")));
    assert!(has_video_extension(Path::new("movie.mp4")));
    assert!(!has_audio_extension(Path::new("clip.webm")));
    assert!(has_video_extension(Path::new("clip.webm")));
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
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("lock subdirectory");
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

#[test]
fn should_scan_video_files_into_library_items_with_sidecar_cover() {
    let dir = temp_dir("video-scan");
    fs::create_dir_all(&dir).expect("create fixture dir");
    fs::write(dir.join("Song.wav"), sample_wav()).expect("write audio fixture");
    fs::write(dir.join("Clip.mp4"), b"placeholder video bytes").expect("write video fixture");
    fs::write(dir.join("Clip.jpg"), b"sidecar cover").expect("write cover fixture");

    let report = scan_media_folder(&dir, &HashMap::new());
    assert!(
        report.errors.is_empty(),
        "unexpected errors: {:?}",
        report.errors
    );
    assert_eq!(report.scanned_files, 2);
    assert_eq!(report.items.len(), 2);
    assert_eq!(report.seen_paths.len(), 2);

    let video = report
        .items
        .iter()
        .find(|item| item.title == "Clip")
        .expect("video item");
    assert!(
        video
            .source_path
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with("clip.mp4")
    );
    assert!(video.duration.is_none());
    assert!(
        video.thumbnail.is_some(),
        "stem sidecar cover should resolve"
    );
    let audio = report
        .items
        .iter()
        .find(|item| item.title == "Song")
        .expect("audio item");
    assert!(audio.duration.is_some());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_report_scan_progress_and_honor_cooperative_cancel() {
    let dir = temp_dir("progress");
    fs::create_dir_all(&dir).expect("create fixture dir");
    let sample = sample_wav();
    fs::write(dir.join("a.wav"), &sample).expect("write a.wav");
    fs::write(dir.join("b.wav"), &sample).expect("write b.wav");
    fs::write(dir.join("notes.txt"), b"not audio").expect("write non-audio");

    let mut events = Vec::new();
    let report = scan_media_folder_with_progress(
        &dir,
        &HashMap::new(),
        |progress| events.push(progress.clone()),
        || false,
    );
    assert_eq!(report.items.len(), 2);
    assert!(
        events.iter().any(|progress| {
            progress.phase == ScanPhase::Enumerating && progress.candidates >= 1
        })
    );
    assert!(events.iter().any(|progress| {
        progress.phase == ScanPhase::Probing && progress.candidates == 2 && progress.processed == 2
    }));

    let report = scan_media_folder_with_progress(&dir, &HashMap::new(), |_| {}, || true);
    assert!(report.items.is_empty());
    assert_eq!(report.scanned_files, 0);
    assert!(
        !report.inventory_complete,
        "cancelled scans must never mark the inventory complete for pruning"
    );

    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let cancel_from_progress = cancel.clone();
    let report = scan_media_folder_with_progress(
        &dir,
        &HashMap::new(),
        |progress| {
            if progress.phase == ScanPhase::Probing {
                cancel_from_progress.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
        || cancel.load(std::sync::atomic::Ordering::Relaxed),
    );
    assert!(!report.inventory_complete);
    assert!(
        report.items.len() < 2,
        "cancel set during probing must stop before all files are processed"
    );

    let _ = fs::remove_dir_all(&dir);
}
