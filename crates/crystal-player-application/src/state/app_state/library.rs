//! Library, persistence, session, and open-action operations for [`AppState`].

use super::*;
use std::collections::VecDeque;

impl AppState {
    pub(super) fn library_views(&self) -> Vec<LibraryEntryView> {
        self.library_cache
            .iter()
            .map(|media| {
                // Never hardcode chrome language here — empty subtitle lets the
                // UI layer pick a localized audio/video kind label.
                let subtitle = match (&media.artist, &media.album) {
                    (Some(artist), Some(album)) => format!("{artist} · {album}"),
                    (Some(artist), None) => artist.clone(),
                    (None, Some(album)) => album.clone(),
                    (None, None) => String::new(),
                };
                LibraryEntryView {
                    id: media.id,
                    title: media.title.clone(),
                    subtitle,
                    is_video: has_video_extension(&media.source_path),
                    thumbnail: media.thumbnail.clone(),
                    duration_label: media
                        .duration
                        .map(format_clock)
                        .unwrap_or_else(|| "--:--".to_owned()),
                    duration_secs: media.duration.map(|duration| duration.as_secs()),
                    is_favorite: self.favorite_ids.contains(&media.id),
                }
            })
            .collect()
    }

    pub(super) fn history_views(&self) -> Vec<HistoryEntryView> {
        let thumbnails = self.library_thumbnail_lookup();
        self.history_cache
            .iter()
            .map(|entry| {
                let is_stream = looks_like_url_key(&entry.source_path);
                let is_video = !is_stream && has_video_extension(&entry.source_path);
                let thumbnail = (!is_stream)
                    .then(|| {
                        thumbnails
                            .get(&normalize_library_path(&entry.source_path))
                            .cloned()
                            .flatten()
                    })
                    .flatten();
                HistoryEntryView {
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
                    is_stream,
                    is_video,
                    thumbnail,
                }
            })
            .collect()
    }

    /// Precomputed normalized-path → thumbnail map; refreshed together with
    /// the library view cache so hot snapshot paths do not rescan the library.
    pub(super) fn library_thumbnail_lookup(&self) -> &HashMap<String, Option<PathBuf>> {
        &self.thumbnail_lookup_cache
    }

    pub(super) fn refresh_library_view_cache(&mut self) {
        self.library_view_cache = self.library_views().into();
        self.thumbnail_lookup_cache = self
            .library_cache
            .iter()
            .map(|media| {
                (
                    normalize_library_path(&media.source_path),
                    media.thumbnail.clone(),
                )
            })
            .collect();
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
        let locale = self.settings.locale;
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(ScanProgressView::default()));
        let thread_cancel = cancel.clone();
        let thread_progress = progress.clone();
        let scanner = Arc::clone(&self.media_scanner);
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
                    let report = scanner.scan_folder_with_progress(
                        &thread_root,
                        &fingerprints,
                        &mut |event| {
                            if let Ok(mut snapshot) = thread_progress.lock() {
                                *snapshot = scan_progress_view(event);
                            }
                        },
                        &|| thread_cancel.load(Ordering::Relaxed),
                    );
                    if thread_cancel.load(Ordering::Relaxed) {
                        return Ok(ScanCompletion {
                            library: None,
                            message: crate::status_messages::scan_cancelled(locale),
                        });
                    }
                    let imported = library.upsert_scanned_media(&report.items)?;
                    let pruned = resolve_prune_count(report.inventory_complete, || {
                        library.prune_missing_under(&thread_root, &report.seen_paths)
                    })?;
                    let library_rows = library.list_library()?;
                    Ok(ScanCompletion {
                        library: Some(library_rows),
                        message: crate::status_messages::scan_complete(
                            locale, &report, imported, pruned,
                        ),
                    })
                })();
                let _ = sender.send(outcome);
            })
            .map_err(|error| {
                LibraryError::Unavailable(format!("failed to start library scan thread: {error}"))
            })?;

        self.scan_receiver = Some(receiver);
        self.scan_cancel = Some(cancel);
        self.scan_progress = Some(
            progress
                .lock()
                .map(|snapshot| snapshot.clone())
                .unwrap_or_default(),
        );
        self.scan_progress_shared = Some(progress);
        self.library_message = Some(crate::status_messages::scanning(locale, root.display()));
        Ok(())
    }

    /// Requests cooperative cancellation of the active library scan. The
    /// worker acknowledges on its next filesystem/probe boundary and then sends
    /// a cancellation completion; the scan state is cleared by the poller.
    pub fn cancel_library_scan(&mut self) {
        if let Some(cancel) = self.scan_cancel.as_ref() {
            cancel.store(true, Ordering::Release);
            self.library_message = Some(crate::status_messages::scan_cancelling(
                self.settings.locale,
            ));
        }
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
        if let Some(shared) = self.scan_progress_shared.as_ref() {
            if let Ok(progress) = shared.lock() {
                self.scan_progress = Some(progress.clone());
            }
        }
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
        self.scan_cancel = None;
        self.scan_progress_shared = None;
        self.scan_progress = None;
        match outcome {
            Ok(ScanCompletion {
                library: Some(library),
                message,
            }) => {
                self.library_cache = library;
                self.library_message = Some(message);
                self.refresh_library_view_cache();
                self.reload_library_cache_async();
            }
            Ok(ScanCompletion {
                library: None,
                message,
            }) => {
                self.library_message = Some(message);
            }
            Err(error) => {
                warn!(%error, "library scan failed");
                let detail =
                    crate::status_messages::library_error_message(self.settings.locale, &error);
                let message = crate::status_messages::scan_failed(self.settings.locale, detail);
                self.library_message = Some(message.clone());
                self.status_message = Some(message);
                self.status_is_error = true;
            }
        }
    }

    pub(super) fn play_library_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        let item = self.library_item_for_id(id)?;
        self.ensure_local_source_exists(&item)?;
        self.begin_media_load(item, PendingLoadAction::PlayLibraryItem)
    }

    /// Source path for a library row, used by the "Reveal in Explorer" action.
    pub fn library_source_path(&self, id: i64) -> Option<PathBuf> {
        self.library_cache
            .iter()
            .find(|media| media.id == id)
            .map(|media| media.source_path.clone())
    }

    /// Called by the Reveal-in-Explorer action when the file is already gone:
    /// remove the stale row/history and make the localized error user-visible.
    pub fn discard_missing_library_item(&mut self, id: i64) -> bool {
        let Some(path) = self.library_source_path(id) else {
            return false;
        };
        self.remove_missing_media(&path);
        self.status_message = Some(crate::status_messages::library_error_message(
            self.settings.locale,
            &LibraryError::MissingFile(path),
        ));
        self.status_is_error = true;
        true
    }

    /// Manually unregisters a media-library row. The underlying file is left
    /// untouched; playback history and saved positions remain separate.
    pub(super) fn remove_library_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        let Some(media) = self
            .library_cache
            .iter()
            .find(|media| media.id == id)
            .cloned()
        else {
            return Err(LibraryError::NotFound(id).into());
        };
        self.library_cache.retain(|media| media.id != id);
        self.favorite_ids.remove(&id);
        self.refresh_library_view_cache();
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_remove_media_by_path(media.source_path.clone());
        }
        self.status_message = Some(crate::status_messages::library_item_removed(
            self.settings.locale,
            &media.title,
        ));
        self.status_is_error = false;
        Ok(())
    }

    fn ensure_local_source_exists(&mut self, item: &MediaItem) -> Result<(), PlaybackCommandError> {
        if let MediaSource::File(path) = &item.source {
            if !path.exists() {
                self.remove_missing_media(path);
                return Err(LibraryError::MissingFile(path.clone()).into());
            }
        }
        Ok(())
    }

    pub(super) fn capture_current_frame_cover(&mut self) -> Result<(), PlaybackCommandError> {
        let Some(path) = self.playing_file_path() else {
            return Err(EngineError::InvalidState("no local video is playing".into()).into());
        };
        if !self.engine.has_video_track() && !has_video_extension(&path) {
            return Err(EngineError::InvalidState("current media has no video".into()).into());
        }
        let destination = self
            .local_metadata
            .prepare_video_capture_cover_path(&path)
            .ok_or_else(|| {
                EngineError::PlaybackFailed("cover cache directory is unavailable".into())
            })?;
        let _ = std::fs::remove_file(&destination);
        self.engine.save_video_frame(&destination)?;
        if !destination.is_file() {
            return Err(EngineError::PlaybackFailed(
                "the current video frame was not written".into(),
            )
            .into());
        }
        self.set_playing_thumbnail(Some(destination.clone()));
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_set_thumbnail(path, destination);
        }
        self.status_message = Some(crate::status_messages::cover_captured(self.settings.locale));
        self.status_is_error = false;
        Ok(())
    }

    /// Removes library/history rows whose local source file has disappeared and
    /// persists the deletion through the fast library IO lane.
    pub(super) fn remove_missing_media(&mut self, source_path: &Path) {
        let key = normalize_library_path(source_path);
        let library_ids: Vec<i64> = self
            .library_cache
            .iter()
            .filter(|media| normalize_library_path(&media.source_path) == key)
            .map(|media| media.id)
            .collect();
        for id in &library_ids {
            self.favorite_ids.remove(id);
        }
        self.library_cache
            .retain(|media| normalize_library_path(&media.source_path) != key);
        if !library_ids.is_empty() {
            self.refresh_library_view_cache();
        }
        let history_ids: Vec<i64> = self
            .history_cache
            .iter()
            .filter(|entry| normalize_library_path(&entry.source_path) == key)
            .map(|entry| entry.id)
            .collect();
        self.history_cache
            .retain(|entry| normalize_library_path(&entry.source_path) != key);
        if !history_ids.is_empty() {
            self.refresh_history_view_cache();
        }
        self.resume_positions.remove(&resume_key(source_path));
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_remove_media_by_path(source_path.to_path_buf());
            for id in history_ids {
                io.enqueue_delete_history(id);
            }
        }
    }

    fn library_item_for_id(&self, id: i64) -> Result<MediaItem, PlaybackCommandError> {
        self.require_library()?;
        self.library_cache
            .iter()
            .find(|media| media.id == id)
            .map(LibraryMedia::to_media_item)
            .ok_or_else(|| LibraryError::NotFound(id).into())
    }

    pub(super) fn play_history_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        let item = self.history_item_for_id(id)?;
        self.ensure_local_source_exists(&item)?;
        self.begin_media_load(item, PendingLoadAction::PlayHistoryItem)
    }

    fn history_item_for_id(&self, id: i64) -> Result<MediaItem, PlaybackCommandError> {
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
            match self.library_cache.iter().find(|media| {
                normalize_library_path(&media.source_path)
                    == normalize_library_path(&entry.source_path)
            }) {
                Some(row) => row.to_media_item(),
                None => {
                    let mut item = MediaItem::from_file_path(&entry.source_path);
                    item.title = entry.title.clone();
                    item.duration = entry.duration;
                    item
                }
            }
        };
        Ok(item)
    }

    /// Appends or promotes a library row in its matching queue lane.
    pub(super) fn queue_library_item(
        &mut self,
        id: i64,
        play_next: bool,
    ) -> Result<(), PlaybackCommandError> {
        let item = self.library_item_for_id(id)?;
        self.enqueue_item(item, play_next)
    }

    /// Appends or promotes a history row in its matching queue lane.
    pub(super) fn queue_history_item(
        &mut self,
        id: i64,
        play_next: bool,
    ) -> Result<(), PlaybackCommandError> {
        let item = self.history_item_for_id(id)?;
        self.enqueue_item(item, play_next)
    }

    fn enqueue_item(
        &mut self,
        item: MediaItem,
        play_next: bool,
    ) -> Result<(), PlaybackCommandError> {
        let lane = Self::lane_for_source(&item.source);
        let play_next_applied = play_next
            && lane == self.active_lane
            && self.queue.current_index().is_some()
            && !self
                .queue
                .current()
                .is_some_and(|current| sources_match(&current.source, &item.source));
        if play_next_applied {
            self.insert_after_current(item.clone())?;
        } else {
            self.push_on_lane(lane, item.clone(), false);
        }
        self.auto_advanced_from = None;
        self.persist_session_queue_async();
        self.status_message = Some(crate::status_messages::queue_item_added(
            self.settings.locale,
            &item.title,
            play_next_applied,
        ));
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
        // 1) Drop clearly non-media extensions up front. Everything else
        //    (including uncommon media container extensions) goes to the engine.
        // 2) Try candidates asynchronously until one succeeds; failures skip to
        //    the next candidate without blocking the UI thread.
        // 3) Remaining candidates enqueue after the first success (validated
        //    again by the engine when they become current).
        self.auto_advanced_from = None;
        let mut skipped = 0usize;
        let mut candidates = VecDeque::new();
        for path in files {
            if is_non_media_extension(&path) {
                warn!(
                    path = %path.display(),
                    "skipping non-media file in OpenPaths selection"
                );
                skipped += 1;
                continue;
            }
            candidates.push_back(path);
        }
        let Some(current_path) = candidates.pop_front() else {
            return Err(LibraryError::Unavailable("no playable files were selected".into()).into());
        };
        let item = MediaItem::from_file_path(current_path.clone());
        self.begin_media_load(
            item,
            PendingLoadAction::OpenPaths {
                current_path,
                remaining: candidates,
                accepted: Vec::new(),
                skipped,
                last_error: None,
            },
        )
    }

    pub(super) fn open_url(&mut self, url: String) -> Result<(), PlaybackCommandError> {
        let url = validate_http_url(&url)?;
        let item = MediaItem::from_url(url);
        self.begin_media_load(item, PendingLoadAction::OpenUrl)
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
            self.library_message =
                Some(crate::status_messages::favorite_added(self.settings.locale));
        } else {
            self.favorite_ids.remove(&id);
            self.library_message = Some(crate::status_messages::favorite_removed(
                self.settings.locale,
            ));
        }
        self.refresh_library_view_cache();
        Ok(())
    }

    pub(super) fn delete_history_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        self.require_library()?;
        let Some(entry) = self.history_cache.iter().find(|entry| entry.id == id) else {
            return Err(LibraryError::NotFound(id).into());
        };
        let key = resume_key(&entry.source_path);
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_delete_history(id);
        }
        self.history_cache.retain(|entry| entry.id != id);
        self.resume_positions.remove(&key);
        self.refresh_history_view_cache();
        self.library_message = Some(crate::status_messages::history_deleted(
            self.settings.locale,
        ));
        Ok(())
    }

    pub(super) fn clear_history(&mut self) -> Result<(), PlaybackCommandError> {
        self.require_library()?;
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_clear_history();
        }
        self.history_cache.clear();
        self.resume_positions.clear();
        self.refresh_history_view_cache();
        self.library_message = Some(crate::status_messages::history_cleared(
            self.settings.locale,
        ));
        Ok(())
    }

    pub(super) fn require_library(&self) -> Result<Arc<dyn MediaLibrary>, PlaybackCommandError> {
        self.library.clone().ok_or_else(|| {
            LibraryError::Unavailable("media library is not configured".into()).into()
        })
    }

    pub(super) fn apply_saved_resume_position(&mut self) {
        let Some(media) = self.engine.current_media() else {
            self.pending_stream_resume = None;
            return;
        };
        if !matches!(
            self.engine.get_state(),
            PlaybackState::Playing | PlaybackState::Paused | PlaybackState::Buffering
        ) {
            self.pending_stream_resume = None;
            return;
        }
        let key = resume_key_for_source(&media.source);
        let is_stream = matches!(&media.source, MediaSource::Url(_));
        let duration = self.engine.get_duration();

        // A pending resume is an immutable snapshot of the original target.
        // Never re-read the mutable resume map here: autosave / pause may have
        // overwritten it with the current playback position while duration was
        // still unknown. If history was cleared meanwhile, cancel the pending
        // target instead of seeking to stale data.
        let pending = self.pending_stream_resume.take().filter(|pending| {
            sources_match(&pending.source, &media.source)
                && self.resume_positions.contains_key(&key)
        });
        let position = if let Some(pending) = pending {
            if is_stream && duration.is_none() {
                self.pending_stream_resume = Some(pending);
                return;
            }
            pending.target
        } else {
            let Some(position) = self.resume_positions.get(&key).copied() else {
                self.pending_stream_resume = None;
                return;
            };
            if is_stream && duration.is_none() {
                if should_resume(position, None, false) {
                    self.pending_stream_resume = Some(PendingStreamResume {
                        source: media.source.clone(),
                        target: position,
                    });
                }
                return;
            }
            position
        };
        self.pending_stream_resume = None;
        if should_resume(position, duration, is_stream) {
            if let Err(error) = self.engine.seek(position) {
                warn!(%error, key = %key.display(), "failed to seek to saved resume position");
            }
        }
    }

    /// Persists the current position for file/URL playback (best effort, async).
    pub(super) fn persist_current_progress(&mut self) {
        if self.pending_stream_resume.is_some() {
            return;
        }
        let Some(progress) = self.current_progress_payload() else {
            return;
        };
        self.remember_resume_position(&progress);
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_progress(progress);
        }
    }

    pub(super) fn persist_current_progress_sync(&mut self) {
        if self.pending_stream_resume.is_some() {
            return;
        }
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
        if self.pending_stream_resume.is_some() {
            return;
        }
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
}

fn scan_progress_view(progress: &ScanProgress) -> ScanProgressView {
    ScanProgressView {
        phase: match progress.phase {
            ScanPhase::Enumerating => ScanPhaseView::Enumerating,
            ScanPhase::Probing => ScanPhaseView::Probing,
        },
        candidates: progress.candidates,
        processed: progress.processed,
        current_path: progress
            .current_path
            .as_ref()
            .map(|path| path.display().to_string()),
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.cancel_pending_load();
        // Detach embedded VO before flushing so a destroyed HWND is not painted.
        let _ = self.engine.set_video_target(None);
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
