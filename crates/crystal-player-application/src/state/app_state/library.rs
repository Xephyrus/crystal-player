//! Library, persistence, session, and open-action operations for [`AppState`].

use super::*;

impl AppState {
    pub(super) fn library_views(&self) -> Vec<LibraryEntryView> {
        self.library_cache
            .iter()
            .map(|media| {
                let subtitle = match (&media.artist, &media.album) {
                    (Some(artist), Some(album)) => format!("{artist} · {album}"),
                    (Some(artist), None) => artist.clone(),
                    (None, Some(album)) => album.clone(),
                    (None, None) => "Local audio".to_owned(),
                };
                LibraryEntryView {
                    id: media.id,
                    title: media.title.clone(),
                    subtitle,
                    duration_label: media
                        .duration
                        .map(format_clock)
                        .unwrap_or_else(|| "--:--".to_owned()),
                    is_favorite: self.favorite_ids.contains(&media.id),
                }
            })
            .collect()
    }

    pub(super) fn history_views(&self) -> Vec<HistoryEntryView> {
        self.history_cache
            .iter()
            .map(|entry| HistoryEntryView {
                id: entry.id,
                title: entry.title.clone(),
                progress_label: format!(
                    "{} / {}",
                    format_clock(entry.position),
                    entry
                        .duration
                        .map(format_clock)
                        .unwrap_or_else(|| "--:--".to_owned())
                ),
                is_stream: looks_like_url_key(&entry.source_path),
            })
            .collect()
    }

    pub(super) fn refresh_library_view_cache(&mut self) {
        self.library_view_cache = self.library_views().into();
    }

    pub(super) fn refresh_history_view_cache(&mut self) {
        self.history_view_cache = self.history_views().into();
    }

    pub(super) fn start_library_scan(
        &mut self,
        scope: LibraryScanScope,
    ) -> Result<(), PlaybackCommandError> {
        if self.scan_receiver.is_some() {
            return Err(
                LibraryError::Unavailable("a library scan is already running".into()).into(),
            );
        }
        let library = self.require_library()?;
        let root = self.resolve_scan_root(scope)?;
        if is_filesystem_root(&root) {
            return Err(LibraryError::Unavailable(
                "refusing to scan a drive root; choose a specific folder instead".into(),
            )
            .into());
        }
        if !root.is_dir() {
            return Err(LibraryError::Unavailable(format!(
                "scan folder not found: {}",
                root.display()
            ))
            .into());
        }

        let (sender, receiver) = mpsc::channel();
        let thread_root = root.clone();
        std::thread::Builder::new()
            .name("crystal-library-scan".into())
            .spawn(move || {
                let outcome = (|| {
                    let fingerprints: HashMap<String, (u64, i64)> = library
                        .list_fingerprints_under(&thread_root)?
                        .into_iter()
                        .filter_map(|fingerprint| {
                            Some((
                                normalize_library_path(&fingerprint.source_path),
                                (fingerprint.file_size_bytes?, fingerprint.mtime_ms?),
                            ))
                        })
                        .collect();
                    let report = scan_media_folder(&thread_root, &fingerprints);
                    let imported = library.upsert_scanned_media(&report.items)?;
                    let pruned = resolve_prune_count(report.inventory_complete, || {
                        library.prune_missing_under(&thread_root, &report.seen_paths)
                    })?;
                    let library_rows = library.list_library()?;
                    let mut details = Vec::new();
                    if !report.errors.is_empty() {
                        details.push(format!("{} error(s)", report.errors.len()));
                    }
                    if !report.inventory_complete {
                        details.push("prune skipped (incomplete folder walk)".into());
                    }
                    let details = if details.is_empty() {
                        String::new()
                    } else {
                        format!(", {}", details.join(", "))
                    };
                    Ok(ScanCompletion {
                        library: library_rows,
                        message: format!(
                            "Scanned {} file(s): imported/updated {}, unchanged {}, \
                             skipped {}, pruned {}{}",
                            report.scanned_files,
                            imported,
                            report.unchanged_files,
                            report.skipped_files,
                            pruned,
                            details
                        ),
                    })
                })();
                let _ = sender.send(outcome);
            })
            .map_err(|error| {
                LibraryError::Unavailable(format!("failed to start library scan thread: {error}"))
            })?;

        self.scan_receiver = Some(receiver);
        self.library_message = Some(format!("Scanning {} ...", root.display()));
        Ok(())
    }

    pub(super) fn resolve_scan_root(
        &self,
        scope: LibraryScanScope,
    ) -> Result<PathBuf, PlaybackCommandError> {
        match scope {
            LibraryScanScope::MusicFolder => default_music_dir().ok_or_else(|| {
                LibraryError::Unavailable("music folder is not available on this system".into())
                    .into()
            }),
            LibraryScanScope::DemoFolder => resolve_demo_media_path()
                .and_then(|path| path.parent().map(Path::to_path_buf))
                .ok_or_else(|| {
                    LibraryError::Unavailable("demo media folder was not found".into()).into()
                }),
            LibraryScanScope::Folder(path) => Ok(absolute_library_path(&path)),
        }
    }

    pub(super) fn poll_library_scan(&mut self) {
        let outcome = match self.scan_receiver.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(LibraryError::Unavailable(
                    "library scan thread ended unexpectedly".into(),
                ))),
            },
            None => None,
        };
        let Some(outcome) = outcome else {
            return;
        };
        self.scan_receiver = None;
        match outcome {
            Ok(ScanCompletion { library, message }) => {
                self.library_cache = library;
                self.library_message = Some(message);
                self.refresh_library_view_cache();
                self.reload_library_cache_async();
            }
            Err(error) => {
                warn!(%error, "library scan failed");
                self.library_message = Some(format!("Library scan failed: {error}"));
                self.status_message = Some(format!("Library scan failed: {error}"));
            }
        }
    }

    pub(super) fn play_library_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        self.require_library()?;
        let item = self
            .library_cache
            .iter()
            .find(|media| media.id == id)
            .map(LibraryMedia::to_media_item)
            .ok_or(LibraryError::NotFound(id))?;
        self.load_media(&item)?;
        self.queue.push(item, true);
        self.auto_advanced_from = None;
        self.engine.play()?;
        self.persist_session_queue_async();
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    pub(super) fn play_history_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        self.require_library()?;
        let entry = self
            .history_cache
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
            .ok_or(LibraryError::NotFound(id))?;
        let item = if looks_like_url_key(&entry.source_path) {
            let mut item = MediaItem::from_url(entry.source_path.to_string_lossy().into_owned());
            item.title = entry.title.clone();
            item.duration = entry.duration;
            item
        } else {
            match self
                .library_cache
                .iter()
                .find(|media| media.source_path == entry.source_path)
            {
                Some(row) => row.to_media_item(),
                None => {
                    let mut item = MediaItem::from_file_path(&entry.source_path);
                    item.title = entry.title.clone();
                    item.duration = entry.duration;
                    item
                }
            }
        };
        self.load_media(&item)?;
        self.queue.push(item, true);
        self.auto_advanced_from = None;
        self.engine.play()?;
        self.persist_session_queue_async();
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    pub(super) fn open_paths(&mut self, paths: Vec<PathBuf>) -> Result<(), PlaybackCommandError> {
        let files: Vec<PathBuf> = paths
            .into_iter()
            .map(|path| absolute_library_path(&path))
            .filter(|path| path.is_file())
            .collect();
        if files.is_empty() {
            return Err(LibraryError::Unavailable("no existing files were selected".into()).into());
        }

        // Open Files batch policy:
        // 1) Drop non-audio extensions up front (txt/pdf must not clog the queue
        //    or burn multi-second mpv load attempts).
        // 2) Among audio-extension candidates, try load until one succeeds so a
        //    leading corrupt/unplayable file does not abort the whole selection.
        // 3) Remaining audio-extension siblings enqueue without pre-loading;
        //    the engine still validates them when they become current.
        self.auto_advanced_from = None;
        let mut accepted: Vec<PathBuf> = Vec::new();
        let mut skipped = 0usize;
        let mut last_error: Option<PlaybackCommandError> = None;
        let mut playing = false;

        for path in files {
            if !has_audio_extension(&path) {
                warn!(
                    path = %path.display(),
                    "skipping non-audio file in OpenPaths selection"
                );
                skipped += 1;
                continue;
            }
            let item = MediaItem::from_file_path(path.clone());
            if !playing {
                match self.load_media(&item) {
                    Ok(()) => {
                        self.queue.push(item, true);
                        accepted.push(path);
                        playing = true;
                    }
                    Err(error) => {
                        warn!(
                            path = %path.display(),
                            %error,
                            "skipping unplayable file during OpenPaths"
                        );
                        skipped += 1;
                        last_error = Some(error);
                    }
                }
                continue;
            }
            self.queue.push(item, false);
            accepted.push(path);
        }

        if !playing {
            return Err(last_error.unwrap_or_else(|| {
                LibraryError::Unavailable("no playable files were selected".into()).into()
            }));
        }

        self.engine.play()?;
        self.persist_session_queue_async();
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_upsert_paths(accepted);
        }
        if skipped > 0 {
            let detail = last_error
                .map(|error| format!(" ({error})"))
                .unwrap_or_default();
            self.library_message = Some(format!(
                "Opened selection; skipped {skipped} unplayable or non-audio file(s).{detail}"
            ));
        }
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    pub(super) fn open_url(&mut self, url: String) -> Result<(), PlaybackCommandError> {
        let url = validate_http_url(&url)?;
        let item = MediaItem::from_url(url);
        if let Err(error) = self.load_media(&item) {
            self.library_message = Some(format!("Failed to open stream: {error}"));
            return Err(error);
        }
        self.queue.push(item, true);
        self.auto_advanced_from = None;
        self.engine.play()?;
        self.persist_session_queue_async();
        self.library_message =
            Some("Streaming http(s) via mpv — resume applies when duration is known.".into());
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    pub(super) fn toggle_favorite(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        self.require_library()?;
        if !self.library_cache.iter().any(|media| media.id == id) {
            return Err(LibraryError::NotFound(id).into());
        }
        let is_favorite = !self.favorite_ids.contains(&id);
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_set_favorite(id, is_favorite);
        }
        if is_favorite {
            self.favorite_ids.insert(id);
            self.library_message = Some("Added to favorites".into());
        } else {
            self.favorite_ids.remove(&id);
            self.library_message = Some("Removed from favorites".into());
        }
        self.refresh_library_view_cache();
        Ok(())
    }

    pub(super) fn require_library(&self) -> Result<Arc<dyn MediaLibrary>, PlaybackCommandError> {
        self.library.clone().ok_or_else(|| {
            LibraryError::Unavailable("media library is not configured".into()).into()
        })
    }

    pub(super) fn apply_saved_resume_position(&mut self) {
        let Some(media) = self.engine.current_media() else {
            return;
        };
        let key = resume_key_for_source(&media.source);
        if let Some(position) = self.resume_positions.get(&key).copied() {
            let is_stream = matches!(&media.source, MediaSource::Url(_));
            if should_resume(position, self.engine.get_duration(), is_stream) {
                if let Err(error) = self.engine.seek(position) {
                    warn!(%error, key = %key.display(), "failed to seek to saved resume position");
                }
            }
        }
    }

    /// Persists the current position for file/URL playback (best effort, async).
    pub(super) fn persist_current_progress(&mut self) {
        let Some(progress) = self.current_progress_payload() else {
            return;
        };
        self.remember_resume_position(&progress);
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_progress(progress);
        }
    }

    pub(super) fn persist_current_progress_sync(&mut self) {
        let Some(progress) = self.current_progress_payload() else {
            return;
        };
        self.remember_resume_position(&progress);
        if let Some(io) = self.library_io.as_ref() {
            io.write_progress_and_wait(progress);
        }
    }

    /// Pause / stop: enqueue progress then briefly wait so a process kill is
    /// less likely to lose the last position, without blocking for the full
    /// Drop timeout when the worker is wedged.
    pub(super) fn persist_current_progress_brief(&mut self) {
        let Some(progress) = self.current_progress_payload() else {
            return;
        };
        self.remember_resume_position(&progress);
        if let Some(io) = self.library_io.as_ref() {
            io.write_progress_and_wait_brief(progress);
        }
    }

    pub(super) fn remember_resume_position(&mut self, progress: &PlaybackProgress) {
        self.resume_positions
            .insert(resume_key(&progress.source_path), progress.position);
    }

    pub(super) fn current_progress_payload(&self) -> Option<PlaybackProgress> {
        let state = self.engine.get_state();
        if matches!(
            state,
            PlaybackState::Idle
                | PlaybackState::Loading
                | PlaybackState::Error
                | PlaybackState::Stopped
        ) {
            return None;
        }
        let media = self.current_media_with_cover()?;
        let source_path = match &media.source {
            MediaSource::File(path) => path.clone(),
            MediaSource::Url(url) => PathBuf::from(url),
        };
        let position = self.engine.get_position();
        if position.is_zero() && state != PlaybackState::Ended {
            return None;
        }
        Some(PlaybackProgress {
            source_path,
            title: media.title,
            position,
            duration: self.engine.get_duration(),
        })
    }

    pub(super) fn maybe_autosave_progress(&mut self) {
        if !self.engine.get_state().is_playing() {
            return;
        }
        let position = self.engine.get_position();
        if position < Duration::from_secs(5) {
            return;
        }
        if self
            .last_autosaved_position
            .is_some_and(|saved| saved == position)
        {
            return;
        }
        let due = self
            .last_progress_autosave
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(5));
        if !due {
            return;
        }
        self.persist_current_progress();
        self.last_progress_autosave = Some(Instant::now());
        self.last_autosaved_position = Some(position);
    }

    pub(super) fn restore_session_queue(&mut self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        let session = match io.load_session_and_wait() {
            Ok(session) => session,
            Err(error) => {
                warn!(%error, "failed to restore session queue");
                return;
            }
        };
        if session.entries.is_empty() {
            return;
        }
        let desired_current = session.current_index;
        let original_len = session.entries.len();
        let mut restored_current = None;
        self.queue.clear();
        for (original_index, entry) in session.entries.into_iter().enumerate() {
            let mut item = match entry.source {
                MediaSource::File(path) => {
                    let path = absolute_library_path(&path);
                    if !path.is_file() {
                        warn!(
                            path = %path.display(),
                            "skipping missing local file from session queue"
                        );
                        continue;
                    }
                    MediaItem::from_file_path(path)
                }
                MediaSource::Url(url) => MediaItem::from_url(url),
            };
            item.title = entry.title;
            let new_index = self.queue.push(item, false);
            if desired_current == Some(original_index) {
                restored_current = Some(new_index);
            }
        }
        if let Some(index) = restored_current {
            let _ = self.queue.select(index);
        } else if !self.queue.items().is_empty() {
            let _ = self.queue.select(0);
        }
        // Persist a cleaned queue when missing files were dropped.
        if self.queue.items().len() != original_len {
            self.persist_session_queue_async();
        }
        // Do not auto-play on launch.
    }

    pub(super) fn poll_library_changes(&mut self) {
        let dirty = self
            .library_io
            .as_ref()
            .is_some_and(LibraryIoQueue::take_cache_dirty);
        if dirty {
            // Coalesced async refresh: replacing cache_reload_rx drops older
            // responses, so a previously requested snapshot can never overwrite
            // the newer history/library state (including progress writes).
            self.reload_library_cache_async();
        }
    }

    pub(super) fn persist_session_queue_async(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        io.enqueue_session(self.session_queue_snapshot());
    }

    pub(super) fn persist_session_queue_sync(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        io.write_session_and_wait(self.session_queue_snapshot());
    }

    pub(super) fn session_queue_snapshot(&self) -> SessionQueue {
        SessionQueue {
            entries: self
                .queue
                .items()
                .iter()
                .map(|item| SessionQueueEntry {
                    source: item.source.clone(),
                    title: item.title.clone(),
                })
                .collect(),
            current_index: self.queue.current_index(),
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.persist_current_progress_sync();
        self.persist_session_queue_sync();
    }
}

/// Key matching what the SQLite repository stores as history `source_path`.
fn resume_key(path: &Path) -> PathBuf {
    if looks_like_url_key(path) {
        path.to_path_buf()
    } else {
        PathBuf::from(normalize_library_path(path))
    }
}

fn resume_key_for_source(source: &MediaSource) -> PathBuf {
    match source {
        MediaSource::File(path) => resume_key(path),
        MediaSource::Url(url) => resume_key(Path::new(url)),
    }
}
