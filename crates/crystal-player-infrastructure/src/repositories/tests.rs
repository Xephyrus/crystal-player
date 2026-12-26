use super::*;

fn scanned(path: &str, title: &str, seconds: u64) -> ScannedMedia {
    scanned_with_fingerprint(path, title, seconds, Some(1_024), Some(1_700_000_000_000))
}

fn scanned_with_fingerprint(
    path: &str,
    title: &str,
    seconds: u64,
    file_size_bytes: Option<u64>,
    mtime_ms: Option<i64>,
) -> ScannedMedia {
    ScannedMedia {
        source_path: PathBuf::from(path),
        title: title.into(),
        artist: Some("Artist".into()),
        album: Some("Album".into()),
        duration: Some(Duration::from_secs(seconds)),
        thumbnail: None,
        file_size_bytes,
        mtime_ms,
    }
}

#[test]
fn should_upsert_and_update_library_media() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    assert!(library.list_library().expect("empty list").is_empty());

    let written = library
        .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha", 12)])
        .expect("first upsert");
    assert_eq!(written, 1);
    let items = library.list_library().expect("list");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Alpha");
    assert_eq!(items[0].duration, Some(Duration::from_secs(12)));
    let original_id = items[0].id;

    library
        .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha (remastered)", 13)])
        .expect("second upsert");
    let items = library.list_library().expect("list after update");
    assert_eq!(items.len(), 1, "same source path must not duplicate");
    assert_eq!(items[0].id, original_id);
    assert_eq!(items[0].title, "Alpha (remastered)");
    assert_eq!(items[0].duration, Some(Duration::from_secs(13)));

    let by_path = library
        .find_media_by_path(Path::new("F:/music/a.wav"))
        .expect("find by path")
        .expect("row exists");
    assert_eq!(by_path.id, original_id);
    assert!(
        library
            .get_library_item(original_id)
            .expect("get by id")
            .is_some()
    );
    assert!(
        library
            .find_media_by_path(Path::new("F:/music/missing.wav"))
            .expect("missing lookup")
            .is_none()
    );
}

#[test]
fn should_update_only_thumbnail_path_preserving_metadata() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha", 12)])
        .expect("seed");

    library
        .update_thumbnail_path(
            Path::new("F:/music/a.wav"),
            Some(Path::new("F:/covers/a.jpg")),
        )
        .expect("set thumbnail");
    let item = library
        .find_media_by_path(Path::new("F:/music/a.wav"))
        .expect("find")
        .expect("row");
    assert_eq!(item.thumbnail, Some(PathBuf::from("F:/covers/a.jpg")));
    assert_eq!(item.title, "Alpha");
    assert_eq!(item.artist.as_deref(), Some("Artist"));
    assert_eq!(item.duration, Some(Duration::from_secs(12)));

    library
        .update_thumbnail_path(Path::new("F:/music/a.wav"), None)
        .expect("clear thumbnail");
    let item = library
        .find_media_by_path(Path::new("F:/music/a.wav"))
        .expect("find")
        .expect("row");
    assert!(item.thumbnail.is_none());
    assert_eq!(item.duration, Some(Duration::from_secs(12)));
}

#[test]
fn should_preserve_user_captured_thumbnail_across_auto_probe_upserts() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    let path = Path::new("F:/movies/clip.mp4");
    library
        .upsert_scanned_media(&[scanned("F:/movies/clip.mp4", "Clip", 120)])
        .expect("seed");
    let custom = Path::new("F:/covers/abc.capture.png");
    let automatic = Path::new("F:/covers/auto.jpg");
    library
        .set_user_thumbnail_path(path, Some(custom))
        .expect("set custom cover");

    library
        .update_thumbnail_path(path, Some(automatic))
        .expect("automatic refresh");
    let item = library
        .find_media_by_path(path)
        .expect("find")
        .expect("row");
    assert_eq!(item.thumbnail, Some(custom.to_path_buf()));

    // Duration backfill / rescan upsert must not replace the user's frame.
    library
        .upsert_scanned_media(&[scanned("F:/movies/clip.mp4", "Clip", 121)])
        .expect("upsert backfill");
    let item = library
        .find_media_by_path(path)
        .expect("find")
        .expect("row");
    assert_eq!(item.thumbnail, Some(custom.to_path_buf()));
    assert_eq!(item.duration, Some(Duration::from_secs(121)));

    // Clearing the custom cover re-enables automatic cover updates.
    library
        .set_user_thumbnail_path(path, None)
        .expect("clear custom cover");
    library
        .update_thumbnail_path(path, Some(automatic))
        .expect("auto refresh after clear");
    let item = library
        .find_media_by_path(path)
        .expect("find")
        .expect("row");
    assert_eq!(item.thumbnail, Some(automatic.to_path_buf()));
}

#[test]
fn should_record_progress_and_keep_one_history_row_per_path() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    let path = Path::new("F:/music/a.wav");
    assert_eq!(library.resume_position(path).expect("empty resume"), None);

    let mut progress = PlaybackProgress {
        source_path: path.to_path_buf(),
        title: "Alpha".into(),
        position: Duration::from_millis(12_345),
        duration: Some(Duration::from_secs(180)),
    };
    library.record_progress(&progress).expect("record progress");
    assert_eq!(
        library.resume_position(path).expect("resume"),
        Some(Duration::from_millis(12_345))
    );
    let history = library.list_history().expect("history");
    assert_eq!(history.len(), 1);
    let entry_id = history[0].id;
    assert_eq!(history[0].position, Duration::from_millis(12_345));
    assert_eq!(history[0].duration, Some(Duration::from_secs(180)));

    progress.position = Duration::from_millis(45_000);
    progress.title = "Alpha 2".into();
    library.record_progress(&progress).expect("update progress");
    let history = library.list_history().expect("history after update");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, entry_id);
    assert_eq!(history[0].position, Duration::from_millis(45_000));
    assert_eq!(history[0].title, "Alpha 2");
    assert_eq!(
        library.resume_position(path).expect("resume after update"),
        Some(Duration::from_millis(45_000))
    );
    assert_eq!(
        library.list_resume_positions().expect("resume positions"),
        vec![(
            PathBuf::from(path_to_db_string(path)),
            Duration::from_millis(45_000)
        )]
    );

    let entry = library
        .get_history_entry(entry_id)
        .expect("get history entry")
        .expect("row exists");
    assert_eq!(entry.source_path, path);
    assert!(
        library
            .get_history_entry(999_999)
            .expect("unknown history lookup")
            .is_none()
    );
}

#[test]
fn should_add_list_and_remove_favorites() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .upsert_scanned_media(&[
            scanned("F:/music/a.wav", "Alpha", 30),
            scanned("F:/music/b.wav", "Beta", 40),
        ])
        .expect("seed library");
    let items = library.list_library().expect("list library");
    let alpha_id = items
        .iter()
        .find(|item| item.title == "Alpha")
        .expect("Alpha row")
        .id;
    let beta_id = items
        .iter()
        .find(|item| item.title == "Beta")
        .expect("Beta row")
        .id;
    assert!(
        library
            .list_favorites()
            .expect("empty favorites")
            .is_empty()
    );

    library.set_favorite(beta_id, true).expect("favorite Beta");
    library
        .set_favorite(alpha_id, true)
        .expect("favorite Alpha");
    let favorites = library.list_favorites().expect("list favorites");
    assert_eq!(
        favorites
            .iter()
            .map(|item| item.title.as_str())
            .collect::<Vec<_>>(),
        vec!["Alpha", "Beta"]
    );

    library
        .set_favorite(alpha_id, false)
        .expect("unfavorite Alpha");
    let favorites = library.list_favorites().expect("favorites after remove");
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites[0].id, beta_id);

    // Favoriting an unknown row is rejected by the foreign key.
    assert!(library.set_favorite(999_999, true).is_err());
}

#[test]
fn should_store_fingerprints_and_list_them_under_root() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .upsert_scanned_media(&[
            scanned_with_fingerprint(
                "F:/music/album/a.wav",
                "Alpha",
                12,
                Some(2_048),
                Some(1_700_000_000_100),
            ),
            scanned_with_fingerprint(
                "F:/other/b.wav",
                "Beta",
                20,
                Some(4_096),
                Some(1_700_000_000_200),
            ),
        ])
        .expect("seed");

    let under_music = library
        .list_fingerprints_under(Path::new(r"F:\Music"))
        .expect("list under music");
    assert_eq!(under_music.len(), 1);
    assert_eq!(
        under_music[0].source_path,
        PathBuf::from(normalize_library_path(Path::new("F:/music/album/a.wav")))
    );
    assert_eq!(under_music[0].file_size_bytes, Some(2_048));
    assert_eq!(under_music[0].mtime_ms, Some(1_700_000_000_100));

    let under_other = library
        .list_fingerprints_under(Path::new("F:/other"))
        .expect("list under other");
    assert_eq!(under_other.len(), 1);
    assert_eq!(
        under_other[0].source_path,
        PathBuf::from(normalize_library_path(Path::new("F:/other/b.wav")))
    );
}

#[test]
fn should_find_and_prune_with_mixed_path_separators() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .upsert_scanned_media(&[scanned("F:/music/keep.wav", "Keep", 10)])
        .expect("seed");
    let found = library
        .find_media_by_path(Path::new(r"F:\Music\keep.wav"))
        .expect("lookup")
        .expect("row exists across separator/case variants");
    assert_eq!(found.title, "Keep");

    let pruned = library
        .prune_missing_under(
            Path::new(r"F:\Music"),
            &[PathBuf::from(r"F:\Music\keep.wav")],
        )
        .expect("prune with mixed separators");
    assert_eq!(pruned, 0);
    assert_eq!(library.list_library().expect("list").len(), 1);
}

#[test]
fn should_prune_missing_paths_only_under_scanned_root() {
    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .upsert_scanned_media(&[
            scanned("F:/music/keep.wav", "Keep", 10),
            scanned("F:/music/gone.wav", "Gone", 11),
            scanned("F:/other/stay.wav", "Stay", 12),
        ])
        .expect("seed");
    let gone_id = library
        .find_media_by_path(Path::new("F:/music/gone.wav"))
        .expect("find gone")
        .expect("gone exists")
        .id;
    library
        .set_favorite(gone_id, true)
        .expect("favorite gone so cascade can be checked");

    let pruned = library
        .prune_missing_under(Path::new("F:/music"), &[PathBuf::from("F:/music/keep.wav")])
        .expect("prune");
    assert_eq!(pruned, 1);

    let items = library.list_library().expect("list after prune");
    let titles: Vec<_> = items.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, vec!["Keep", "Stay"]);
    assert!(
        library
            .list_favorites()
            .expect("favorites after cascade")
            .is_empty()
    );
}

#[test]
fn should_save_and_load_session_queue_with_file_and_url() {
    use crystal_player_domain::{MediaSource, SessionQueue, SessionQueueEntry, SessionQueueLane};

    let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
    library
        .save_session_queue(&SessionQueue {
            entries: vec![
                SessionQueueEntry {
                    source: MediaSource::File(PathBuf::from("F:/music/a.wav")),
                    title: "Alpha".into(),
                    lane: Some(SessionQueueLane::Audio),
                },
                SessionQueueEntry {
                    source: MediaSource::Url("https://example.com/b.mp3".into()),
                    title: "Beta".into(),
                    lane: Some(SessionQueueLane::Video),
                },
            ],
            current_index: Some(1),
        })
        .expect("save session");
    let loaded = library.load_session_queue().expect("load session");
    assert_eq!(loaded.entries.len(), 2);
    assert_eq!(loaded.current_index, Some(1));
    assert_eq!(loaded.entries[0].title, "Alpha");
    assert_eq!(loaded.entries[0].lane, Some(SessionQueueLane::Audio));
    assert_eq!(loaded.entries[1].lane, Some(SessionQueueLane::Video));
    assert!(matches!(
        loaded.entries[1].source,
        MediaSource::Url(ref url) if url == "https://example.com/b.mp3"
    ));
}

#[test]
fn should_persist_library_and_history_in_file_database() {
    let dir = std::env::temp_dir().join(format!(
        "crystal-player-repository-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("library.db");
    let entry_id;
    {
        let library = SqliteMediaLibrary::open_path(&path).expect("open file library");
        library
            .upsert_scanned_media(&[scanned("F:/music/a.wav", "Alpha", 30)])
            .expect("upsert");
        let items = library.list_library().expect("list");
        entry_id = items[0].id;
        library
            .record_progress(&PlaybackProgress {
                source_path: PathBuf::from("F:/music/a.wav"),
                title: "Alpha".into(),
                position: Duration::from_secs(10),
                duration: Some(Duration::from_secs(30)),
            })
            .expect("record");
    }
    {
        let reopened = SqliteMediaLibrary::open_path(&path).expect("reopen file library");
        let items = reopened.list_library().expect("list after reopen");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, entry_id);
        assert_eq!(
            reopened
                .resume_position(Path::new("F:/music/a.wav"))
                .expect("resume after reopen"),
            Some(Duration::from_secs(10))
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
