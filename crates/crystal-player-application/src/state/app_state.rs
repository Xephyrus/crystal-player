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
use super::rules::{
    apply_media_overlay, looks_like_url_key, relative_seek_target, resolve_prune_count,
    should_resume, sources_match, validate_http_url,
};
use super::{
    HistoryEntryView, LibraryEntryView, NavigationSection, NavigationState, PlaybackSnapshot,
    QueueEntryView, format_clock,
};
use crate::commands::{LibraryScanScope, PlaybackCommand, PlaybackCommandError};

mod library;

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
    /// Precomputed immutable view rows reused by every snapshot until data changes.
    library_view_cache: Arc<[LibraryEntryView]>,
    history_view_cache: Arc<[HistoryEntryView]>,
    /// Saved resume positions keyed by normalized source path / raw URL key.
    resume_positions: HashMap<PathBuf, Duration>,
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
        // Two file connections (WAL) so the slow upsert lane does not hold the
        // same mutex as progress / session / favorite writes on the fast lane.
        match (
            SqliteMediaLibrary::open_default(),
            SqliteMediaLibrary::open_default(),
        ) {
            (Ok(library), Ok(upsert_library)) => {
                state.attach_library_lanes(Arc::new(library), Arc::new(upsert_library));
            }
            (Err(error), _) | (_, Err(error)) => {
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
            library_view_cache: Arc::from([]),
            history_view_cache: Arc::from([]),
            resume_positions: HashMap::new(),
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
        // Tests share one in-memory handle across both lanes.
        self.attach_library_lanes(Arc::clone(&library), library);
    }

    fn attach_library_lanes(
        &mut self,
        library: Arc<dyn MediaLibrary>,
        upsert_library: Arc<dyn MediaLibrary>,
    ) {
        self.library_io = Some(LibraryIoQueue::start_lanes(
            Arc::clone(&library),
            upsert_library,
        ));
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

    #[cfg(test)]
    pub(crate) fn apply_library_cache_snapshot_for_test(&mut self, snapshot: LibraryCacheSnapshot) {
        self.apply_library_cache_snapshot(snapshot);
    }

    #[cfg(test)]
    pub(crate) fn favorite_ids_for_test(&self) -> &HashSet<i64> {
        &self.favorite_ids
    }

    fn apply_library_cache_snapshot(&mut self, snapshot: LibraryCacheSnapshot) {
        self.library_cache = snapshot.library;
        self.history_cache = snapshot.history;
        // Keep optimistic favorite toggles while a favorite write is in flight,
        // or while another dirty refresh is already queued (a LoadCaches reply
        // started before that write must not flash the old stars).
        let skip_favorite_ids = self
            .library_io
            .as_ref()
            .is_some_and(|io| io.has_pending_favorite_writes() || io.has_pending_refresh());
        if !skip_favorite_ids {
            self.favorite_ids = snapshot.favorite_ids;
        }
        self.refresh_library_view_cache();
        self.refresh_history_view_cache();
        // Resume positions are maintained optimistically by persist_current_progress;
        // only seed the initial map so an older queued snapshot cannot roll them back.
        if self.resume_positions.is_empty() {
            self.resume_positions = snapshot.resume_positions;
        }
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
        self.poll_library_changes();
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
                self.persist_current_progress_brief();
            }
            PlaybackCommand::Stop => {
                self.persist_current_progress_brief();
                self.engine.stop()?;
            }
            PlaybackCommand::TogglePlayPause => {
                if self.engine.get_state().is_playing() {
                    self.engine.pause()?;
                    self.persist_current_progress_brief();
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
                let path = absolute_library_path(&resolve_demo_media_path().ok_or_else(|| {
                    EngineError::LoadFailed(
                        "demo media not found (expected resources/demo/sample.wav under the workspace)"
                            .into(),
                    )
                })?);
                // Cover art is resolved off the UI thread by the shell after load.
                let item = MediaItem::from_file_path(path.clone());
                // Prefer an existing queue row for the same demo path so repeated
                // Load Demo clicks do not flood the session queue.
                if let Some(index) = self.queue.items().iter().position(|queued| {
                    matches!(
                        &queued.source,
                        MediaSource::File(existing)
                            if absolute_library_path(existing) == path
                    )
                }) {
                    let previous = self.queue.current_index();
                    self.auto_advanced_from = None;
                    self.load_media(&item)?;
                    if let Err(error) = self.queue.select(index) {
                        if let Some(prev) = previous {
                            let _ = self.queue.select(prev);
                        }
                        return Err(error.into());
                    }
                    self.engine.play()?;
                } else {
                    // Load first so a failed load does not leave the queue pointing
                    // at an item that is not playing.
                    self.load_media(&item)?;
                    self.queue.push(item, true);
                    self.auto_advanced_from = None;
                }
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
            library: self.library_view_cache.clone(),
            history: self.history_view_cache.clone(),
            is_scanning: self.scan_receiver.is_some(),
            library_message: self.library_message.clone(),
            is_refreshing: self.cache_reload_rx.is_some()
                || self
                    .library_io
                    .as_ref()
                    .is_some_and(|io| io.has_pending_upserts() || io.has_pending_refresh()),
        }
    }

    fn load_media(&mut self, item: &MediaItem) -> Result<(), PlaybackCommandError> {
        // Brief wait so next/prev / OpenPaths are less likely to lose the prior
        // track's position on a process kill (same policy as pause/stop).
        self.persist_current_progress_brief();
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
}

#[cfg(test)]
mod tests;
