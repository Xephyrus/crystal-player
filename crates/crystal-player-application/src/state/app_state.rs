//! Root application state.

use crystal_player_common::{cycle_playback_speed, resolve_demo_media_path};
use crystal_player_domain::{
    LibraryError, LibraryMedia, MediaItem, MediaLibrary, MediaSource, PlaybackHistoryEntry,
    PlaybackProgress, PlaybackQueue, PlaybackState, QueueError, SessionQueue, SessionQueueEntry,
};
use crystal_player_engine::{EngineError, MediaEngine, create_default_engine};
use crystal_player_infrastructure::absolute_library_path;
use crystal_player_infrastructure::has_audio_extension;
use crystal_player_infrastructure::is_filesystem_root;
use crystal_player_infrastructure::normalize_library_path;
use crystal_player_infrastructure::platform::default_music_dir;
use crystal_player_infrastructure::repositories::SqliteMediaLibrary;
use crystal_player_infrastructure::scanner::scan_media_folder;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use tracing::{info, warn};

use super::library_io::{LibraryCacheSnapshot, LibraryIoQueue};
use super::{
    HistoryEntryView, LibraryEntryView, NavigationSection, NavigationState, PlaybackSnapshot,
    QueueEntryView, format_clock,
};
use crate::commands::{LibraryScanScope, PlaybackCommand, PlaybackCommandError};

/// Coordinates navigation and playback for the desktop shell.
pub struct AppState {
    navigation: NavigationState,
    engine: Box<dyn MediaEngine>,
    queue: PlaybackQueue,
    status_message: Option<String>,
    /// Prevents repeatedly auto-advancing from the same ended index.
    auto_advanced_from: Option<usize>,
    /// Metadata overlay for the engine's current media (survives ClearQueue).
    playing_item: Option<MediaItem>,
    /// Optional media-library store (disk in production, in-memory in tests).
    library: Option<Arc<dyn MediaLibrary>>,
    /// Cached library rows for UI snapshots.
    library_cache: Vec<LibraryMedia>,
    /// Cached history rows for UI snapshots.
    history_cache: Vec<PlaybackHistoryEntry>,
    /// Library row ids currently marked as favorites.
    favorite_ids: HashSet<i64>,
    /// Library scan/status feedback, separate from playback errors.
    library_message: Option<String>,
    /// In-flight background library scan receiver.
    scan_receiver: Option<Receiver<Result<ScanCompletion, LibraryError>>>,
    /// Last time progress was auto-saved while playing.
    last_progress_autosave: Option<Instant>,
    /// Position recorded by the last auto-save (skip redundant writes).
    last_autosaved_position: Option<Duration>,
    /// Serial writer for progress / session persistence (avoids async/sync races).
    library_io: Option<LibraryIoQueue>,
    /// In-flight async library/history/favorites cache reload.
    cache_reload_rx: Option<Receiver<LibraryCacheSnapshot>>,
}

struct ScanCompletion {
    library: Vec<LibraryMedia>,
    message: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("navigation", &self.navigation)
            .field("status_message", &self.status_message)
            .field("queue_len", &self.queue.len())
            .field("playback", &self.engine.get_state())
            .field("library_len", &self.library_cache.len())
            .field("is_scanning", &self.scan_receiver.is_some())
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// Creates application state with the process-default media engine.
    pub fn new() -> Self {
        let created = create_default_engine();
        let mut state = Self::with_engine(created.engine);
        if let Some(notice) = created.startup_notice {
            state.status_message = Some(notice);
        }
        match SqliteMediaLibrary::open_default() {
            Ok(library) => state.attach_library(Arc::new(library)),
            Err(error) => {
                warn!(%error, "media library unavailable at startup");
                if state.status_message.is_none() {
                    state.status_message = Some(format!("media library unavailable: {error}"));
                }
            }
        }
        state
    }

    /// Creates application state around an injected media engine.
    pub fn with_engine(engine: Box<dyn MediaEngine>) -> Self {
        info!("initializing application state");
        Self {
            navigation: NavigationState::new(),
            engine,
            queue: PlaybackQueue::new(),
            status_message: None,
            auto_advanced_from: None,
            playing_item: None,
            library: None,
            library_cache: Vec::new(),
            history_cache: Vec::new(),
            favorite_ids: HashSet::new(),
            library_message: None,
            scan_receiver: None,
            last_progress_autosave: None,
            last_autosaved_position: None,
            library_io: None,
            cache_reload_rx: None,
        }
    }

    /// Creates application state with injected media engine and library store.
    pub fn with_engine_and_library(
        engine: Box<dyn MediaEngine>,
        library: Arc<dyn MediaLibrary>,
    ) -> Self {
        let mut state = Self::with_engine(engine);
        state.attach_library(library);
        state
    }

    fn attach_library(&mut self, library: Arc<dyn MediaLibrary>) {
        self.library_io = Some(LibraryIoQueue::start(library.clone()));
        self.library = Some(library);
        self.reload_library_cache();
        self.restore_session_queue();
    }

    /// Updates the sticky playing-item cover after a background resolve.
    pub fn set_playing_thumbnail(&mut self, thumbnail: Option<PathBuf>) {
        if let Some(item) = self.playing_item.as_mut() {
            item.thumbnail = thumbnail;
        }
    }

    /// Returns whether the sticky playing item already has a cover path.
    pub fn playing_has_thumbnail(&self) -> bool {
        self.playing_item
            .as_ref()
            .is_some_and(|item| item.thumbnail.is_some())
    }

    /// Returns the current playing source path when it is a local file.
    pub fn playing_file_path(&self) -> Option<PathBuf> {
        match self.playing_item.as_ref().map(|item| &item.source) {
            Some(MediaSource::File(path)) => Some(path.clone()),
            _ => None,
        }
    }

    fn reload_library_cache(&mut self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        let snapshot = io.load_caches_and_wait();
        self.apply_library_cache_snapshot(snapshot);
    }

    fn reload_library_cache_async(&mut self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        io.enqueue_load_caches(tx);
        self.cache_reload_rx = Some(rx);
    }

    fn apply_library_cache_snapshot(&mut self, snapshot: LibraryCacheSnapshot) {
        self.library_cache = snapshot.library;
        self.history_cache = snapshot.history;
        self.favorite_ids = snapshot.favorite_ids;
        if let Some(message) = snapshot.message {
            self.library_message = Some(message);
        }
    }

    fn poll_library_cache_reload(&mut self) {
        let Some(receiver) = self.cache_reload_rx.as_ref() else {
            return;
        };
        match receiver.try_recv() {
            Ok(snapshot) => {
                self.cache_reload_rx = None;
                self.apply_library_cache_snapshot(snapshot);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.cache_reload_rx = None;
            }
        }
    }

    /// Returns the navigation state.
    pub fn navigation(&self) -> &NavigationState {
        &self.navigation
    }

    /// Returns a mutable navigation state.
    pub fn navigation_mut(&mut self) -> &mut NavigationState {
        &mut self.navigation
    }

    /// Navigates to the given shell section.
    pub fn navigate_to(&mut self, section: NavigationSection) {
        info!(section = section.label(), "navigating");
        self.navigation.navigate_to(section);
    }

    /// Sets the library status message shown on Library / History pages.
    pub fn set_library_message(&mut self, message: impl Into<String>) {
        self.library_message = Some(message.into());
    }

    /// Returns the active navigation section.
    pub fn current_section(&self) -> NavigationSection {
        self.navigation.current()
    }

    /// Latest user-visible playback status or error, if any.
    pub fn status_message(&self) -> Option<&str> {
        self.status_message.as_deref()
    }

    /// Clears any user-visible status message.
    pub fn clear_status_message(&mut self) {
        self.status_message = None;
    }

    /// Stores a user-visible status message.
    pub fn set_status_message(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
    }

    /// Builds a UI-facing playback snapshot from the engine.
    ///
    /// May auto-advance the queue when the current track has ended.
    pub fn playback_snapshot(&mut self) -> PlaybackSnapshot {
        self.poll_engine();
        self.poll_library_scan();
        self.poll_library_upsert();
        self.poll_library_cache_reload();
        self.maybe_auto_advance();
        self.maybe_autosave_progress();
        self.snapshot_from_engine()
    }

    /// Returns the engine duration without running queue auto-advance.
    ///
    /// Used by interactive seek so a click on the progress bar cannot
    /// unexpectedly skip to the next track while state is `Ended`.
    pub fn engine_duration(&mut self) -> Option<Duration> {
        self.poll_engine();
        self.engine.get_duration()
    }

    /// Executes a playback command and records a status message on failure.
    pub fn dispatch_playback(
        &mut self,
        command: PlaybackCommand,
    ) -> Result<(), PlaybackCommandError> {
        match self.execute_playback(command) {
            Ok(()) => {
                self.status_message = None;
                Ok(())
            }
            Err(error) => {
                self.status_message = Some(error.to_string());
                if matches!(error, PlaybackCommandError::Library(_)) {
                    self.library_message = Some(error.to_string());
                }
                Err(error)
            }
        }
    }

    /// Executes a playback command against the engine / queue.
    pub fn execute_playback(
        &mut self,
        command: PlaybackCommand,
    ) -> Result<(), PlaybackCommandError> {
        match command {
            PlaybackCommand::Play => self.engine.play()?,
            PlaybackCommand::Pause => {
                self.engine.pause()?;
                // User-driven pause must flush progress before the next action.
                self.persist_current_progress_sync();
            }
            PlaybackCommand::Stop => {
                self.persist_current_progress_sync();
                self.engine.stop()?;
            }
            PlaybackCommand::TogglePlayPause => {
                if self.engine.get_state().is_playing() {
                    self.engine.pause()?;
                    self.persist_current_progress_sync();
                } else if self.engine.current_media().is_some() {
                    self.engine.play()?;
                } else if let Some(item) = self.queue.current().cloned() {
                    self.load_and_play(&item, true)?;
                } else {
                    return Err(PlaybackCommandError::NoMedia);
                }
            }
            PlaybackCommand::Seek(position) => {
                if self.engine.current_media().is_none() {
                    return Err(PlaybackCommandError::NoMedia);
                }
                self.auto_advanced_from = None;
                self.engine.seek(position)?;
            }
            PlaybackCommand::SeekBy(delta_secs) => {
                if self.engine.current_media().is_none() {
                    return Err(PlaybackCommandError::NoMedia);
                }
                self.auto_advanced_from = None;
                let current = self.engine.get_position();
                let target = relative_seek_target(current, self.engine.get_duration(), delta_secs);
                self.engine.seek(target)?;
            }
            PlaybackCommand::SetVolume(volume) => self.engine.set_volume(volume)?,
            PlaybackCommand::AdjustVolume(delta) => {
                let next = (self.engine.get_volume() + delta).clamp(0.0, 1.0);
                self.engine.set_volume(next)?;
            }
            PlaybackCommand::SetMuted(muted) => self.engine.set_muted(muted)?,
            PlaybackCommand::ToggleMute => {
                let muted = self.engine.is_muted();
                self.engine.set_muted(!muted)?;
            }
            PlaybackCommand::SetSpeed(speed) => self.engine.set_speed(speed)?,
            PlaybackCommand::CycleSpeedForward => {
                let next = cycle_playback_speed(self.engine.get_speed(), true);
                self.engine.set_speed(next)?;
            }
            PlaybackCommand::CycleSpeedBackward => {
                let next = cycle_playback_speed(self.engine.get_speed(), false);
                self.engine.set_speed(next)?;
            }
            PlaybackCommand::LoadDemo => {
                let path = resolve_demo_media_path().ok_or_else(|| {
                    EngineError::LoadFailed(
                        "demo media not found (expected resources/demo/sample.wav under the workspace)"
                            .into(),
                    )
                })?;
                // Cover art is resolved off the UI thread by the shell after load.
                let item = MediaItem::from_file_path(path);
                // Load first so a failed load does not leave the queue pointing
                // at an item that is not playing.
                self.load_media(&item)?;
                self.queue.push(item, true);
                self.auto_advanced_from = None;
                self.persist_session_queue_async();
                self.navigate_to(NavigationSection::Player);
            }
            PlaybackCommand::PlayNext => {
                self.play_adjacent(true)?;
            }
            PlaybackCommand::PlayPrevious => {
                self.play_adjacent(false)?;
            }
            PlaybackCommand::PlayQueueIndex(index) => {
                let previous = self.queue.current_index();
                let item =
                    self.queue
                        .items()
                        .get(index)
                        .cloned()
                        .ok_or(QueueError::OutOfBounds {
                            index,
                            len: self.queue.len(),
                        })?;
                self.auto_advanced_from = None;
                self.load_media(&item)?;
                if let Err(error) = self.queue.select(index) {
                    if let Some(prev) = previous {
                        let _ = self.queue.select(prev);
                    }
                    return Err(error.into());
                }
                self.engine.play()?;
                self.persist_session_queue_async();
                self.navigate_to(NavigationSection::Player);
            }
            PlaybackCommand::ClearQueue => {
                self.queue.clear();
                self.auto_advanced_from = None;
                self.persist_session_queue_async();
            }
            PlaybackCommand::OpenPaths(paths) => {
                self.open_paths(paths)?;
            }
            PlaybackCommand::OpenUrl(url) => {
                self.open_url(url)?;
            }
            PlaybackCommand::ScanLibrary(scope) => {
                self.start_library_scan(scope)?;
            }
            PlaybackCommand::PlayLibraryItem(id) => {
                self.play_library_item(id)?;
            }
            PlaybackCommand::PlayHistoryItem(id) => {
                self.play_history_item(id)?;
            }
            PlaybackCommand::ToggleFavorite(id) => {
                self.toggle_favorite(id)?;
            }
        }

        Ok(())
    }

    fn poll_engine(&mut self) {
        self.engine.poll();
        if let Some(error) = self.engine.take_runtime_error() {
            self.status_message = Some(error);
        }
    }

    fn snapshot_from_engine(&self) -> PlaybackSnapshot {
        PlaybackSnapshot {
            state: self.engine.get_state(),
            current_media: self.current_media_with_cover(),
            position: self.engine.get_position(),
            duration: self.engine.get_duration(),
            volume: self.engine.get_volume(),
            speed: self.engine.get_speed(),
            is_muted: self.engine.is_muted(),
            queue: self.queue_views(),
            has_previous: self.queue.has_previous(),
            has_next: self.queue.has_next(),
            library: self.library_views(),
            history: self.history_views(),
            is_scanning: self.scan_receiver.is_some(),
            library_message: self.library_message.clone(),
        }
    }

    fn load_media(&mut self, item: &MediaItem) -> Result<(), PlaybackCommandError> {
        // Flush prior item progress before replacing the engine media.
        self.persist_current_progress_sync();
        self.engine.load(&item.source)?;
        self.playing_item = Some(item.clone());
        // Autosave cooldown / position are per-source; reset so the new track
        // is not gated by the previous item's wall-clock or Duration value.
        self.last_progress_autosave = None;
        self.last_autosaved_position = None;
        self.apply_saved_resume_position();
        Ok(())
    }

    fn load_and_play(
        &mut self,
        item: &MediaItem,
        autoplay: bool,
    ) -> Result<(), PlaybackCommandError> {
        self.load_media(item)?;
        if autoplay {
            self.engine.play()?;
        }
        Ok(())
    }

    fn play_adjacent(&mut self, forward: bool) -> Result<(), PlaybackCommandError> {
        let item = if forward {
            self.queue.peek_next()?.clone()
        } else {
            self.queue.peek_previous()?.clone()
        };
        self.auto_advanced_from = None;
        // Load first so a failure leaves the queue selection unchanged.
        self.load_media(&item)?;
        if forward {
            let _ = self.queue.select_next();
        } else {
            let _ = self.queue.select_previous();
        }
        self.engine.play()?;
        self.persist_session_queue_async();
        Ok(())
    }

    /// Engine snapshots omit cover paths and may only know the file-stem title;
    /// overlay metadata from the sticky playing item and the selected queue row.
    fn current_media_with_cover(&self) -> Option<MediaItem> {
        let mut media = self.engine.current_media()?;
        for overlay in [self.playing_item.as_ref(), self.queue.current()]
            .into_iter()
            .flatten()
        {
            if sources_match(&media.source, &overlay.source) {
                apply_media_overlay(&mut media, overlay);
            }
        }
        Some(media)
    }

    fn queue_views(&self) -> Vec<QueueEntryView> {
        let current = self.queue.current_index();
        self.queue
            .items()
            .iter()
            .enumerate()
            .map(|(index, item)| QueueEntryView {
                index,
                title: item.title.clone(),
                is_current: current == Some(index),
            })
            .collect()
    }

    fn maybe_auto_advance(&mut self) {
        if self.engine.get_state() != PlaybackState::Ended {
            return;
        }
        let Some(index) = self.queue.current_index() else {
            return;
        };
        if self.auto_advanced_from == Some(index) {
            return;
        }
        let Ok(item) = self.queue.peek_next().cloned() else {
            return;
        };

        // Remember the attempt so a failing next track does not spin forever.
        self.auto_advanced_from = Some(index);
        match self.load_media(&item) {
            Ok(()) => {
                let _ = self.queue.select_next();
                if let Err(error) = self.engine.play() {
                    self.status_message = Some(error.to_string());
                }
                self.persist_session_queue_async();
            }
            Err(error) => {
                self.status_message = Some(error.to_string());
            }
        }
    }

    fn library_views(&self) -> Vec<LibraryEntryView> {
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

    fn history_views(&self) -> Vec<HistoryEntryView> {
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

    fn start_library_scan(&mut self, scope: LibraryScanScope) -> Result<(), PlaybackCommandError> {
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

    fn resolve_scan_root(&self, scope: LibraryScanScope) -> Result<PathBuf, PlaybackCommandError> {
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

    fn poll_library_scan(&mut self) {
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
                self.reload_history_cache();
            }
            Err(error) => {
                warn!(%error, "library scan failed");
                self.library_message = Some(format!("Library scan failed: {error}"));
                self.status_message = Some(format!("Library scan failed: {error}"));
            }
        }
    }

    fn reload_history_cache(&mut self) {
        // Keep list_* reads on the serial IO worker (async so scan completion
        // does not block the UI thread on a second round-trip).
        self.reload_library_cache_async();
    }

    fn play_library_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        let item = if let Some(row) = self.library_cache.iter().find(|media| media.id == id) {
            row.to_media_item()
        } else {
            let library = self.require_library()?;
            library
                .get_library_item(id)?
                .ok_or(LibraryError::NotFound(id))?
                .to_media_item()
        };
        self.load_media(&item)?;
        self.queue.push(item, true);
        self.auto_advanced_from = None;
        self.engine.play()?;
        self.persist_session_queue_async();
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    fn play_history_item(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        let library = self.require_library()?;
        let entry = library
            .get_history_entry(id)?
            .ok_or(LibraryError::NotFound(id))?;
        let item = if looks_like_url_key(&entry.source_path) {
            let mut item = MediaItem::from_url(entry.source_path.to_string_lossy().into_owned());
            item.title = entry.title.clone();
            item.duration = entry.duration;
            item
        } else {
            match library.find_media_by_path(&entry.source_path)? {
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

    fn open_paths(&mut self, paths: Vec<PathBuf>) -> Result<(), PlaybackCommandError> {
        let audio_paths: Vec<PathBuf> = paths
            .into_iter()
            .map(|path| absolute_library_path(&path))
            .filter(|path| path.is_file() && has_audio_extension(path))
            .collect();
        if audio_paths.is_empty() {
            return Err(
                LibraryError::Unavailable("no supported audio files were selected".into()).into(),
            );
        }

        let mut first_index = None;
        for path in &audio_paths {
            let item = MediaItem::from_file_path(path.clone());
            let index = self.queue.push(item, false);
            if first_index.is_none() {
                first_index = Some(index);
            }
        }
        let index = first_index.expect("audio_paths non-empty");
        let item = self.queue.items()[index].clone();
        self.auto_advanced_from = None;
        self.load_media(&item)?;
        self.queue.select(index)?;
        self.engine.play()?;
        self.persist_session_queue_async();
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_upsert_paths(audio_paths);
        }
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    fn open_url(&mut self, url: String) -> Result<(), PlaybackCommandError> {
        let url = validate_http_url(&url)?;
        let item = MediaItem::from_url(url);
        self.status_message = Some(format!("Opening stream: {}", item.title));
        self.library_message = Some(format!("Opening stream: {}", item.title));
        self.load_media(&item)?;
        self.queue.push(item, true);
        self.auto_advanced_from = None;
        self.engine.play()?;
        self.persist_session_queue_async();
        self.library_message =
            Some("Streaming http(s) via mpv — scrub and resume work like local files.".into());
        self.navigate_to(NavigationSection::Player);
        Ok(())
    }

    fn toggle_favorite(&mut self, id: i64) -> Result<(), PlaybackCommandError> {
        let in_cache = self.library_cache.iter().any(|media| media.id == id);
        if !in_cache {
            let library = self.require_library()?;
            if library.get_library_item(id)?.is_none() {
                return Err(LibraryError::NotFound(id).into());
            }
        }
        let library = self.require_library()?;
        let is_favorite = !self.favorite_ids.contains(&id);
        library.set_favorite(id, is_favorite)?;
        if is_favorite {
            self.favorite_ids.insert(id);
            self.library_message = Some("Added to favorites".into());
        } else {
            self.favorite_ids.remove(&id);
            self.library_message = Some("Removed from favorites".into());
        }
        Ok(())
    }

    fn require_library(&self) -> Result<Arc<dyn MediaLibrary>, PlaybackCommandError> {
        self.library.clone().ok_or_else(|| {
            LibraryError::Unavailable("media library is not configured".into()).into()
        })
    }

    fn apply_saved_resume_position(&mut self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        let Some(media) = self.engine.current_media() else {
            return;
        };
        let key = match &media.source {
            MediaSource::File(path) => path.clone(),
            MediaSource::Url(url) => PathBuf::from(url),
        };
        match io.resume_position_and_wait(key.clone()) {
            Ok(Some(position)) => {
                if should_resume(position, self.engine.get_duration()) {
                    if let Err(error) = self.engine.seek(position) {
                        warn!(%error, key = %key.display(), "failed to seek to saved resume position");
                    }
                }
            }
            Ok(None) => {}
            Err(error) => {
                warn!(%error, "failed to read saved resume position");
                self.library_message = Some(format!("Failed to read resume position: {error}"));
            }
        }
    }

    /// Persists the current position for file/URL playback (best effort, async).
    fn persist_current_progress(&mut self) {
        let Some(progress) = self.current_progress_payload() else {
            return;
        };
        if let Some(io) = self.library_io.as_ref() {
            io.enqueue_progress(progress);
        }
    }

    fn persist_current_progress_sync(&mut self) {
        let Some(progress) = self.current_progress_payload() else {
            return;
        };
        if let Some(io) = self.library_io.as_ref() {
            io.write_progress_and_wait(progress);
        }
    }

    fn current_progress_payload(&self) -> Option<PlaybackProgress> {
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

    fn maybe_autosave_progress(&mut self) {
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

    fn restore_session_queue(&mut self) {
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

    fn poll_library_upsert(&mut self) {
        let dirty = self
            .library_io
            .as_ref()
            .is_some_and(LibraryIoQueue::take_library_dirty);
        if dirty {
            // Upsert already finished on the worker; a short barrier read keeps
            // the Library page current without an extra async hop.
            self.reload_library_cache();
        }
    }

    fn persist_session_queue_async(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        io.enqueue_session(self.session_queue_snapshot());
    }

    fn persist_session_queue_sync(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        io.write_session_and_wait(self.session_queue_snapshot());
    }

    fn session_queue_snapshot(&self) -> SessionQueue {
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

fn apply_media_overlay(media: &mut MediaItem, overlay: &MediaItem) {
    if !overlay.title.is_empty() {
        media.title = overlay.title.clone();
    }
    if overlay.thumbnail.is_some() {
        media.thumbnail = overlay.thumbnail.clone();
    }
    if media.duration.is_none() {
        media.duration = overlay.duration;
    }
}

fn should_resume(position: Duration, duration: Option<Duration>) -> bool {
    const MIN_RESUME_POSITION: Duration = Duration::from_secs(5);
    const END_MARGIN: Duration = Duration::from_secs(5);
    position > MIN_RESUME_POSITION
        && duration.is_none_or(|duration| position.saturating_add(END_MARGIN) < duration)
}

/// Runs prune only when the folder walk finished without gaps.
fn resolve_prune_count(
    inventory_complete: bool,
    prune: impl FnOnce() -> Result<usize, LibraryError>,
) -> Result<usize, LibraryError> {
    if inventory_complete { prune() } else { Ok(0) }
}

fn validate_http_url(raw: &str) -> Result<String, LibraryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LibraryError::Unavailable("URL is empty".into()));
    }
    // Reject control / exotic whitespace; encode ordinary spaces for paste UX.
    if trimmed.chars().any(|ch| ch.is_whitespace() && ch != ' ') {
        return Err(LibraryError::Unavailable(
            "URL must not contain whitespace".into(),
        ));
    }
    let normalized = trimmed.replace(' ', "%20");
    let lower = normalized.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(LibraryError::Unavailable(
            "only http:// and https:// URLs are supported".into(),
        ));
    }
    Ok(normalized)
}

fn looks_like_url_key(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    let lower = raw.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn sources_match(left: &MediaSource, right: &MediaSource) -> bool {
    match (left, right) {
        (MediaSource::File(a), MediaSource::File(b)) => a == b,
        (MediaSource::Url(a), MediaSource::Url(b)) => a == b,
        _ => false,
    }
}

/// Computes an absolute seek target for a relative seek, clamped only when the
/// media duration is known (streams often report no duration at all).
fn relative_seek_target(
    current: Duration,
    duration: Option<Duration>,
    delta_secs: i64,
) -> Duration {
    let offset = Duration::from_secs(delta_secs.unsigned_abs());
    let target = if delta_secs >= 0 {
        current.saturating_add(offset)
    } else {
        current.saturating_sub(offset)
    };
    duration.map_or(target, |duration| target.min(duration))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crystal_player_domain::{PlaybackState, ScannedMedia};
    use crystal_player_engine::{EngineError, MediaEngine, MockEngine};
    use crystal_player_infrastructure::repositories::SqliteMediaLibrary;
    use std::fs;
    use std::thread;
    use std::time::Duration;
    use std::time::Instant;

    fn test_state() -> AppState {
        AppState::with_engine(Box::new(MockEngine::new()))
    }

    /// Test double whose `load` always fails; other methods delegate to Mock.
    struct FailingLoadEngine {
        inner: MockEngine,
    }

    impl FailingLoadEngine {
        fn always_fail() -> Self {
            Self {
                inner: MockEngine::new(),
            }
        }
    }

    impl MediaEngine for FailingLoadEngine {
        fn load(&mut self, _source: &MediaSource) -> Result<(), EngineError> {
            Err(EngineError::LoadFailed("forced load failure".into()))
        }

        fn play(&mut self) -> Result<(), EngineError> {
            self.inner.play()
        }

        fn pause(&mut self) -> Result<(), EngineError> {
            self.inner.pause()
        }

        fn stop(&mut self) -> Result<(), EngineError> {
            self.inner.stop()
        }

        fn seek(&mut self, position: Duration) -> Result<(), EngineError> {
            self.inner.seek(position)
        }

        fn set_volume(&mut self, volume: f32) -> Result<(), EngineError> {
            self.inner.set_volume(volume)
        }

        fn set_speed(&mut self, speed: f64) -> Result<(), EngineError> {
            self.inner.set_speed(speed)
        }

        fn set_muted(&mut self, muted: bool) -> Result<(), EngineError> {
            self.inner.set_muted(muted)
        }

        fn get_position(&self) -> Duration {
            self.inner.get_position()
        }

        fn get_duration(&self) -> Option<Duration> {
            self.inner.get_duration()
        }

        fn get_state(&self) -> PlaybackState {
            self.inner.get_state()
        }

        fn get_volume(&self) -> f32 {
            self.inner.get_volume()
        }

        fn get_speed(&self) -> f64 {
            self.inner.get_speed()
        }

        fn is_muted(&self) -> bool {
            self.inner.is_muted()
        }

        fn current_media(&self) -> Option<MediaItem> {
            self.inner.current_media()
        }

        fn poll(&mut self) {
            self.inner.poll();
        }
    }

    #[test]
    fn should_load_demo_and_navigate_to_player() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");

        assert_eq!(state.current_section(), NavigationSection::Player);

        let snapshot = state.playback_snapshot();
        assert!(snapshot.current_media.is_some());
        assert_eq!(snapshot.state, PlaybackState::Paused);
        assert_eq!(snapshot.duration, Some(Duration::from_secs(180)));
        assert_eq!(snapshot.queue.len(), 1);
        assert!(snapshot.queue[0].is_current);
        assert!(
            snapshot
                .current_media
                .as_ref()
                .and_then(|media| media.thumbnail.as_ref())
                .is_none(),
            "LoadDemo leaves cover to the shell background resolver"
        );
    }

    #[test]
    fn should_reject_toggle_without_media_and_record_status() {
        let mut state = test_state();
        let error = state
            .dispatch_playback(PlaybackCommand::TogglePlayPause)
            .expect_err("toggle without media");

        assert_eq!(error, PlaybackCommandError::NoMedia);
        assert_eq!(state.status_message(), Some("no media is loaded"));
    }

    #[test]
    fn should_toggle_play_pause_after_load() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("play");
        assert!(state.playback_snapshot().is_playing());

        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("pause");
        assert_eq!(state.playback_snapshot().state, PlaybackState::Paused);
    }

    #[test]
    fn should_clear_status_message_after_successful_command() {
        let mut state = test_state();
        let _ = state.dispatch_playback(PlaybackCommand::TogglePlayPause);
        assert!(state.status_message().is_some());

        state
            .dispatch_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        assert!(state.status_message().is_none());
    }

    #[test]
    fn should_seek_and_adjust_volume() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::Seek(Duration::from_secs(30)))
            .expect("seek");
        assert_eq!(state.playback_snapshot().position, Duration::from_secs(30));

        state
            .execute_playback(PlaybackCommand::SeekBy(-10))
            .expect("seek by");
        assert_eq!(state.playback_snapshot().position, Duration::from_secs(20));

        state
            .execute_playback(PlaybackCommand::SetVolume(0.5))
            .expect("volume");
        state
            .execute_playback(PlaybackCommand::AdjustVolume(0.2))
            .expect("adjust volume");
        assert!((state.playback_snapshot().volume - 0.7).abs() < f32::EPSILON);

        state
            .execute_playback(PlaybackCommand::ToggleMute)
            .expect("mute");
        assert!(state.playback_snapshot().is_muted);
    }

    #[test]
    fn should_navigate_queue_next_and_previous() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");
        assert_eq!(state.playback_snapshot().queue.len(), 2);
        assert!(state.playback_snapshot().has_previous);
        assert!(!state.playback_snapshot().has_next);

        state
            .execute_playback(PlaybackCommand::PlayPrevious)
            .expect("previous");
        let snapshot = state.playback_snapshot();
        assert_eq!(snapshot.queue.iter().filter(|e| e.is_current).count(), 1);
        assert!(snapshot.queue[0].is_current);
        assert!(snapshot.has_next);

        state
            .execute_playback(PlaybackCommand::PlayNext)
            .expect("next");
        assert!(state.playback_snapshot().queue[1].is_current);
    }

    #[test]
    fn should_clear_queue_without_stopping_engine() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("play");
        assert!(state.playback_snapshot().is_playing());
        // Simulate shell finishing background cover resolve before ClearQueue.
        state.set_playing_thumbnail(Some(PathBuf::from("F:/covers/demo.png")));

        state
            .execute_playback(PlaybackCommand::ClearQueue)
            .expect("clear queue");

        let snapshot = state.playback_snapshot();
        assert!(snapshot.queue.is_empty());
        assert!(snapshot.current_media.is_some());
        assert!(snapshot.is_playing());
        assert_eq!(
            snapshot
                .current_media
                .as_ref()
                .and_then(|media| media.thumbnail.as_ref()),
            Some(&PathBuf::from("F:/covers/demo.png")),
            "clearing the queue should keep the sticky playing cover"
        );
    }

    #[test]
    fn should_auto_advance_only_after_successful_load() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");
        // PlayQueueIndex already load+plays.
        state
            .execute_playback(PlaybackCommand::PlayQueueIndex(0))
            .expect("select first");
        assert!(state.playback_snapshot().is_playing());

        let duration = state.engine_duration().expect("duration");
        state
            .execute_playback(PlaybackCommand::Seek(duration))
            .expect("seek to end while playing");
        state.poll_engine();
        assert_eq!(state.engine.get_state(), PlaybackState::Ended);
        assert_eq!(state.queue.current_index(), Some(0));

        let snapshot = state.playback_snapshot();
        assert!(
            snapshot.queue[1].is_current,
            "auto-advance should commit the next queue index after load"
        );
        assert!(snapshot.is_playing());
    }

    #[test]
    fn should_not_mutate_queue_when_reading_engine_duration() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");
        state
            .execute_playback(PlaybackCommand::PlayQueueIndex(0))
            .expect("select first");
        assert!(state.playback_snapshot().is_playing());

        let duration = state.engine_duration().expect("duration");
        state
            .execute_playback(PlaybackCommand::Seek(duration))
            .expect("seek end");
        state.poll_engine();
        assert_eq!(state.engine.get_state(), PlaybackState::Ended);
        assert_eq!(state.queue.current_index(), Some(0));

        let _ = state.engine_duration();
        assert_eq!(
            state.queue.current_index(),
            Some(0),
            "engine_duration must not auto-advance the queue"
        );
    }

    #[test]
    fn should_keep_queue_index_when_adjacent_load_fails() {
        let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
        let path = resolve_demo_media_path().expect("demo path");
        state.queue.push(MediaItem::from_file_path(&path), true);
        state.queue.push(MediaItem::from_file_path(&path), false);
        assert_eq!(state.queue.current_index(), Some(0));

        let error = state
            .dispatch_playback(PlaybackCommand::PlayNext)
            .expect_err("next load should fail");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));
        assert_eq!(
            state.queue.current_index(),
            Some(0),
            "failed PlayNext must not advance the queue"
        );
    }

    #[test]
    fn should_cycle_and_set_playback_speed() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");

        state
            .execute_playback(PlaybackCommand::CycleSpeedForward)
            .expect("cycle forward");
        assert!((state.playback_snapshot().speed - 1.25).abs() < f64::EPSILON);

        state
            .execute_playback(PlaybackCommand::CycleSpeedBackward)
            .expect("cycle backward");
        assert!((state.playback_snapshot().speed - 1.0).abs() < f64::EPSILON);

        state
            .execute_playback(PlaybackCommand::SetSpeed(1.5))
            .expect("set speed");
        assert!((state.playback_snapshot().speed - 1.5).abs() < f64::EPSILON);

        let error = state
            .dispatch_playback(PlaybackCommand::SetSpeed(8.0))
            .expect_err("reject invalid speed");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));
    }

    #[test]
    fn should_play_queue_index() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");

        state
            .execute_playback(PlaybackCommand::PlayQueueIndex(0))
            .expect("play index 0");

        let snapshot = state.playback_snapshot();
        assert!(snapshot.queue[0].is_current);
        assert_eq!(snapshot.state, PlaybackState::Playing);
        assert_eq!(state.current_section(), NavigationSection::Player);
    }

    #[test]
    fn should_seek_forward_when_duration_is_unknown() {
        assert_eq!(
            relative_seek_target(Duration::from_secs(30), None, 10),
            Duration::from_secs(40)
        );
        assert_eq!(
            relative_seek_target(Duration::from_secs(5), None, -10),
            Duration::ZERO
        );
    }

    #[test]
    fn should_clamp_relative_seek_when_duration_is_known() {
        assert_eq!(
            relative_seek_target(Duration::from_secs(170), Some(Duration::from_secs(180)), 10),
            Duration::from_secs(180)
        );
        assert_eq!(
            relative_seek_target(
                Duration::from_secs(170),
                Some(Duration::from_secs(180)),
                -10
            ),
            Duration::from_secs(160)
        );
    }

    #[test]
    fn should_handle_extreme_relative_seek_deltas() {
        let current = Duration::from_secs(30);
        assert_eq!(
            relative_seek_target(current, None, i64::MIN),
            Duration::ZERO
        );
        assert_eq!(
            relative_seek_target(current, None, i64::MAX),
            Duration::from_secs(30 + i64::MAX as u64)
        );
    }

    #[test]
    fn should_not_enqueue_demo_when_load_fails() {
        let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
        let error = state
            .dispatch_playback(PlaybackCommand::LoadDemo)
            .expect_err("load demo should fail");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));

        let snapshot = state.playback_snapshot();
        assert!(snapshot.queue.is_empty());
        assert!(snapshot.current_media.is_none());
        assert_eq!(state.current_section(), NavigationSection::Home);
    }

    #[test]
    fn should_keep_existing_queue_when_demo_load_fails() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        let queue_len = state.queue.len();
        let current_index = state.queue.current_index();

        state.engine = Box::new(FailingLoadEngine::always_fail());
        let error = state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect_err("load demo should fail");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));
        assert_eq!(state.queue.len(), queue_len);
        assert_eq!(state.queue.current_index(), current_index);
    }

    #[test]
    fn should_only_resume_meaningful_positions() {
        assert!(!should_resume(
            Duration::ZERO,
            Some(Duration::from_secs(180))
        ));
        assert!(!should_resume(
            Duration::from_secs(5),
            Some(Duration::from_secs(180))
        ));
        assert!(should_resume(
            Duration::from_secs(6),
            Some(Duration::from_secs(180))
        ));
        assert!(!should_resume(
            Duration::from_secs(176),
            Some(Duration::from_secs(180))
        ));
        assert!(should_resume(Duration::from_secs(30), None));
    }

    #[test]
    fn should_report_library_unavailable_without_a_store() {
        let mut state = test_state();
        let error = state
            .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::DemoFolder))
            .expect_err("no library configured");
        assert!(matches!(error, PlaybackCommandError::Library(_)));
    }

    #[test]
    fn should_refuse_filesystem_root_scans() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
        #[cfg(windows)]
        let root = PathBuf::from(r"C:\");
        #[cfg(not(windows))]
        let root = PathBuf::from("/");
        let error = state
            .dispatch_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(root)))
            .expect_err("drive root must be rejected");
        assert!(matches!(error, PlaybackCommandError::Library(_)));
        assert!(
            state
                .playback_snapshot()
                .library_message
                .as_deref()
                .is_some_and(|message| message.contains("drive root")),
            "expected library_message for rejected root"
        );
    }

    fn temp_test_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("crystal-player-app-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn wait_for_scan(state: &mut AppState) -> PlaybackSnapshot {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let snapshot = state.playback_snapshot();
            if !snapshot.is_scanning {
                return snapshot;
            }
            assert!(
                Instant::now() < deadline,
                "scan did not complete in time: {snapshot:?}"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn should_skip_prune_when_inventory_is_incomplete() {
        let mut prune_called = false;
        let skipped = resolve_prune_count(false, || {
            prune_called = true;
            Ok(99)
        })
        .expect("incomplete inventory should not error");
        assert_eq!(skipped, 0);
        assert!(!prune_called);

        let pruned = resolve_prune_count(true, || Ok(2)).expect("complete inventory");
        assert_eq!(pruned, 2);

        // Incomplete walk must not delete rows that were simply not enumerated.
        let library = SqliteMediaLibrary::open_in_memory().expect("in-memory library");
        library
            .upsert_scanned_media(&[
                ScannedMedia {
                    source_path: PathBuf::from("F:/music/visible.wav"),
                    title: "Visible".into(),
                    artist: None,
                    album: None,
                    duration: Some(Duration::from_secs(10)),
                    thumbnail: None,
                    file_size_bytes: Some(100),
                    mtime_ms: Some(1),
                },
                ScannedMedia {
                    source_path: PathBuf::from("F:/music/hidden.wav"),
                    title: "Hidden".into(),
                    artist: None,
                    album: None,
                    duration: Some(Duration::from_secs(10)),
                    thumbnail: None,
                    file_size_bytes: Some(100),
                    mtime_ms: Some(1),
                },
            ])
            .expect("seed");
        let guarded = resolve_prune_count(false, || {
            library.prune_missing_under(
                Path::new("F:/music"),
                &[PathBuf::from("F:/music/visible.wav")],
            )
        })
        .expect("guarded prune");
        assert_eq!(guarded, 0);
        assert_eq!(library.list_library().expect("list").len(), 2);
    }

    #[test]
    fn should_scan_folder_in_background_and_show_library_in_snapshot() {
        let dir = temp_test_dir("scan-flow");
        let album = dir.join("album");
        fs::create_dir_all(&album).expect("create album folder");
        fs::write(
            album.join("Scan Song.wav"),
            include_bytes!("../../../../resources/demo/sample.wav"),
        )
        .expect("write audio fixture");
        fs::write(dir.join("readme.txt"), b"not audio").expect("write non-audio fixture");

        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
        state
            .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
                dir.clone(),
            )))
            .expect("start scan");
        assert!(state.playback_snapshot().is_scanning);

        let snapshot = wait_for_scan(&mut state);
        assert_eq!(snapshot.library.len(), 1, "{snapshot:?}");
        assert_eq!(snapshot.library[0].title, "Scan Song");
        assert_eq!(snapshot.library[0].subtitle, "Local audio");
        assert!(
            snapshot.library_message.as_deref().is_some_and(|message| {
                message.starts_with(
                    "Scanned 1 file(s): imported/updated 1, unchanged 0, skipped 0, pruned 0",
                )
            }),
            "unexpected scan message: {:?}",
            snapshot.library_message
        );

        // Rescan without changes: skip probe via fingerprints, prune nothing.
        state
            .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
                dir.clone(),
            )))
            .expect("start rescan");
        let rescan = wait_for_scan(&mut state);
        assert_eq!(rescan.library.len(), 1);
        assert!(
            rescan.library_message.as_deref().is_some_and(|message| {
                message.contains("imported/updated 0")
                    && message.contains("unchanged 1")
                    && message.contains("pruned 0")
            }),
            "unexpected rescan message: {:?}",
            rescan.library_message
        );

        // Delete the on-disk file and rescan: prune the stale library row.
        fs::remove_file(album.join("Scan Song.wav")).expect("delete scanned file");
        state
            .execute_playback(PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(
                dir.clone(),
            )))
            .expect("start prune scan");
        let pruned = wait_for_scan(&mut state);
        assert!(pruned.library.is_empty(), "{pruned:?}");
        assert!(
            pruned.library_message.as_deref().is_some_and(|message| {
                message.contains("imported/updated 0") && message.contains("pruned 1")
            }),
            "unexpected prune message: {:?}",
            pruned.library_message
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_persist_progress_and_resume_library_item_and_history_entry() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        let source = PathBuf::from("F:/library/Song.wav");
        library
            .upsert_scanned_media(&[ScannedMedia {
                source_path: source.clone(),
                title: "Song Title".into(),
                artist: Some("Singer".into()),
                album: Some("Album".into()),
                duration: Some(Duration::from_secs(180)),
                thumbnail: None,
                file_size_bytes: None,
                mtime_ms: None,
            }])
            .expect("seed library");

        let mut state =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        let snapshot = state.playback_snapshot();
        assert_eq!(snapshot.library.len(), 1);
        assert_eq!(snapshot.library[0].title, "Song Title");
        assert_eq!(snapshot.library[0].subtitle, "Singer · Album");
        let id = snapshot.library[0].id;

        state
            .execute_playback(PlaybackCommand::PlayLibraryItem(id))
            .expect("play library item");
        let playing = state.playback_snapshot();
        assert_eq!(playing.state, PlaybackState::Playing);
        assert_eq!(playing.title(), "Song Title");
        assert!(playing.position < Duration::from_secs(1));

        state
            .execute_playback(PlaybackCommand::ClearQueue)
            .expect("clear queue");
        assert_eq!(
            state.playback_snapshot().title(),
            "Song Title",
            "metadata overlay should survive ClearQueue"
        );

        state
            .execute_playback(PlaybackCommand::Seek(Duration::from_secs(42)))
            .expect("seek");
        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("pause");
        let history = library.list_history().expect("history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].title, "Song Title");
        assert!(history[0].position >= Duration::from_secs(42));
        assert!(history[0].position < Duration::from_secs(43));
        let history_id = history[0].id;
        drop(state);

        let mut resumed =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        let snapshot = resumed.playback_snapshot();
        assert_eq!(snapshot.history.len(), 1);
        assert_eq!(snapshot.history[0].id, history_id);
        resumed
            .execute_playback(PlaybackCommand::PlayLibraryItem(id))
            .expect("resume library item");
        let resumed_snapshot = resumed.playback_snapshot();
        assert_eq!(resumed_snapshot.state, PlaybackState::Playing);
        assert!(
            resumed_snapshot.position >= Duration::from_secs(42),
            "expected resume near 42s, got {:?}",
            resumed_snapshot.position
        );
        assert!(resumed_snapshot.position < Duration::from_secs(44));

        let mut from_history =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        from_history
            .execute_playback(PlaybackCommand::PlayHistoryItem(history_id))
            .expect("play history entry");
        let from_history_snapshot = from_history.playback_snapshot();
        assert_eq!(from_history_snapshot.state, PlaybackState::Playing);
        assert_eq!(from_history_snapshot.title(), "Song Title");
        assert!(from_history_snapshot.position >= Duration::from_secs(42));
    }

    #[test]
    fn should_validate_http_urls_for_open_url() {
        assert!(validate_http_url("https://example.com/a.mp3").is_ok());
        assert!(validate_http_url("http://example.com/a.mp3").is_ok());
        assert!(validate_http_url("ftp://example.com/a.mp3").is_err());
        assert!(validate_http_url("").is_err());
        assert!(validate_http_url("https://example.com/a\tb.mp3").is_err());
        assert_eq!(
            validate_http_url("https://example.com/a b.mp3").expect("space ok"),
            "https://example.com/a%20b.mp3"
        );
    }

    #[test]
    fn should_open_paths_and_play_first_audio_file() {
        let path = resolve_demo_media_path().expect("demo path");
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        let mut state =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        state
            .execute_playback(PlaybackCommand::OpenPaths(vec![
                path.clone(),
                PathBuf::from("F:/not-audio.txt"),
            ]))
            .expect("open paths");
        let snapshot = state.playback_snapshot();
        assert_eq!(snapshot.queue.len(), 1);
        assert_eq!(snapshot.state, PlaybackState::Playing);
        assert!(snapshot.queue[0].is_current);

        // Open Files upserts into the library on the serial IO worker.
        state.persist_session_queue_sync();
        let snapshot = state.playback_snapshot();
        assert!(
            !snapshot.library.is_empty(),
            "opened audio should appear in library after upsert"
        );
        assert_eq!(library.list_library().expect("list").len(), 1);
    }

    #[test]
    fn should_skip_missing_local_files_when_restoring_session() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        library
            .save_session_queue(&SessionQueue {
                entries: vec![
                    SessionQueueEntry {
                        source: MediaSource::File(PathBuf::from(
                            "F:/crystal-player/missing-session-track.mp3",
                        )),
                        title: "Missing".into(),
                    },
                    SessionQueueEntry {
                        source: MediaSource::Url("https://example.com/keep.mp3".into()),
                        title: "Keep".into(),
                    },
                ],
                current_index: Some(0),
            })
            .expect("save session");

        let mut restored =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        let snapshot = restored.playback_snapshot();
        assert_eq!(snapshot.queue.len(), 1);
        assert_eq!(snapshot.queue[0].title, "Keep");
        assert!(snapshot.queue[0].is_current);
        assert!(!snapshot.is_playing());

        restored.persist_session_queue_sync();
        let cleaned = library.load_session_queue().expect("load cleaned");
        assert_eq!(cleaned.entries.len(), 1);
        assert_eq!(cleaned.current_index, Some(0));
    }

    #[test]
    fn should_open_https_url_into_queue() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        let mut state = AppState::with_engine_and_library(Box::new(MockEngine::new()), library);
        state
            .execute_playback(PlaybackCommand::OpenUrl(
                "https://example.com/stream.mp3".into(),
            ))
            .expect("open url");
        let snapshot = state.playback_snapshot();
        assert_eq!(snapshot.queue.len(), 1);
        assert_eq!(snapshot.state, PlaybackState::Playing);
        assert!(snapshot.is_streaming());
        assert!(snapshot.title().contains("example.com"));
    }

    #[test]
    fn should_restore_session_queue_without_autoplay() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        {
            let mut state =
                AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
            state
                .execute_playback(PlaybackCommand::OpenUrl(
                    "https://example.com/one.mp3".into(),
                ))
                .expect("open first");
            state
                .execute_playback(PlaybackCommand::OpenUrl(
                    "https://example.com/two.mp3".into(),
                ))
                .expect("open second");
            state.persist_session_queue_sync();
        }
        let mut restored =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        let snapshot = restored.playback_snapshot();
        assert_eq!(snapshot.queue.len(), 2);
        assert!(!snapshot.is_playing());
        assert_eq!(snapshot.state, PlaybackState::Idle);
        assert!(snapshot.queue[1].is_current);
    }

    #[test]
    fn should_toggle_favorites_in_snapshot_and_store() {
        let library = Arc::new(SqliteMediaLibrary::open_in_memory().expect("in-memory library"));
        library
            .upsert_scanned_media(&[ScannedMedia {
                source_path: PathBuf::from("F:/library/Favorite.wav"),
                title: "Favorite".into(),
                artist: None,
                album: None,
                duration: Some(Duration::from_secs(30)),
                thumbnail: None,
                file_size_bytes: None,
                mtime_ms: None,
            }])
            .expect("seed library");
        let mut state =
            AppState::with_engine_and_library(Box::new(MockEngine::new()), library.clone());
        let id = state.playback_snapshot().library[0].id;
        assert!(!state.playback_snapshot().library[0].is_favorite);

        state
            .execute_playback(PlaybackCommand::ToggleFavorite(id))
            .expect("favorite");
        assert!(state.playback_snapshot().library[0].is_favorite);
        assert_eq!(library.list_favorites().expect("favorites").len(), 1);

        state
            .execute_playback(PlaybackCommand::ToggleFavorite(id))
            .expect("unfavorite");
        assert!(!state.playback_snapshot().library[0].is_favorite);
        assert!(library.list_favorites().expect("favorites").is_empty());
    }
}
