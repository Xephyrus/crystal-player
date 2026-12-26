//! Root application state.

use crystal_player_common::{
    DEMO_MEDIA_URL, MAX_PLAYBACK_SPEED, MAX_VOLUME, MIN_PLAYBACK_SPEED, MIN_VOLUME,
    absolute_library_path, cycle_playback_speed, default_music_dir, has_video_extension,
    is_filesystem_root, is_non_media_extension, normalize_library_path, resolve_demo_cover_path,
    resolve_demo_media_path,
};
use crystal_player_domain::{
    LibraryError, LibraryMedia, LocalMediaMetadata, MediaItem, MediaLibrary, MediaScanner,
    MediaSource, NullLocalMediaMetadata, NullMediaScanner, PlaybackHistoryEntry, PlaybackProgress,
    PlaybackQueue, PlaybackState, QueueError, ScanPhase, ScanProgress, SessionQueue,
    SessionQueueEntry, SessionQueueLane,
};
use crystal_player_engine::{EngineError, MediaEngine, VideoTarget};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{info, warn};

use super::library_io::{LibraryCacheSnapshot, LibraryIoQueue};
use super::rules::{
    apply_media_overlay, looks_like_url_key, relative_seek_target, resolve_prune_count,
    should_resume, sources_match, validate_http_url,
};
use super::{
    HistoryEntryView, LibraryEntryView, NavigationSection, NavigationState, PlaybackSnapshot,
    QueueEntryView, QueueLane, ScanPhaseView, ScanProgressView, format_clock,
};
use crate::commands::{LibraryScanScope, PlaybackCommand, PlaybackCommandError};
use crate::settings::{AppSettings, PlaybackAdvanceMode, WindowGeometry};

mod commands;
mod library;
mod loading;
mod queue;
mod session;
use self::loading::{PendingLoad, PendingLoadAction};
#[cfg(test)]
use self::queue::shuffled_next_index;
use self::queue::{count_file_names, display_title_for_source};

/// Fast + slow media-library ports (progress / session vs upsert).
pub type LibraryLanes = (Arc<dyn MediaLibrary>, Arc<dyn MediaLibrary>);

/// Coordinates navigation and playback for the desktop shell.
pub struct AppState {
    navigation: NavigationState,
    engine: Box<dyn MediaEngine>,
    /// Active playlist (audio or video). The other lane lives in [`Self::stashed_queue`].
    queue: PlaybackQueue,
    /// Inactive playlist lane (swapped with [`Self::queue`] when the media kind changes).
    stashed_queue: PlaybackQueue,
    /// Whether [`Self::queue`] currently holds the video lane.
    active_lane: QueueLane,
    status_message: Option<String>,
    /// Whether the current status message represents an error (toast styling).
    status_is_error: bool,
    /// Prevents repeatedly auto-advancing from the same ended index.
    auto_advanced_from: Option<usize>,
    /// Metadata overlay for the engine's current media (survives ClearQueue).
    playing_item: Option<MediaItem>,
    /// Optional media-library store (disk in production, in-memory in tests).
    library: Option<Arc<dyn MediaLibrary>>,
    /// Folder scan port (composed at process startup).
    media_scanner: Arc<dyn MediaScanner>,
    /// Local probe / cover-art port (composed at process startup).
    local_metadata: Arc<dyn LocalMediaMetadata>,
    /// Cached library rows for UI snapshots.
    library_cache: Vec<LibraryMedia>,
    /// Cached history rows for UI snapshots.
    history_cache: Vec<PlaybackHistoryEntry>,
    /// Precomputed immutable view rows reused by every snapshot until data changes.
    library_view_cache: Arc<[LibraryEntryView]>,
    /// Normalized library path -> cached thumbnail, rebuilt with the view cache.
    thumbnail_lookup_cache: HashMap<String, Option<PathBuf>>,
    history_view_cache: Arc<[HistoryEntryView]>,
    /// Saved resume positions keyed by normalized source path / raw URL key.
    resume_positions: HashMap<PathBuf, Duration>,
    /// Library row ids currently marked as favorites.
    favorite_ids: HashSet<i64>,
    /// Library scan/status feedback, separate from playback errors.
    library_message: Option<String>,
    /// In-flight background library scan receiver.
    scan_receiver: Option<Receiver<Result<ScanCompletion, LibraryError>>>,
    /// Cooperative cancellation flag shared with the scan worker.
    scan_cancel: Option<Arc<AtomicBool>>,
    /// Latest worker-written progress snapshot (coalesced, no event backlog).
    scan_progress_shared: Option<Arc<Mutex<ScanProgressView>>>,
    /// UI copy of the latest scan progress.
    scan_progress: Option<ScanProgressView>,
    /// Last time progress was auto-saved while playing.
    last_progress_autosave: Option<Instant>,
    /// Position recorded by the last auto-save (skip redundant writes).
    last_autosaved_position: Option<Duration>,
    /// Serial writer for progress / session persistence (avoids async/sync races).
    library_io: Option<LibraryIoQueue>,
    /// In-flight async library/history/favorites cache reload.
    cache_reload_rx: Option<Receiver<LibraryCacheSnapshot>>,
    /// Whether an async native video-target update is in flight.
    video_target_pending: bool,
    /// Completed async video-target result awaiting shell consumption.
    video_target_result: Option<Result<(), String>>,
    /// In-flight non-blocking media load plus the action to finish on success.
    pending_load: Option<PendingLoad>,
    /// Stream resume deferred until mpv publishes duration after load finish.
    /// Captures the original target so autosave cannot overwrite it.
    pending_stream_resume: Option<PendingStreamResume>,
    /// User preferences (locale / appearance / advance modes).
    settings: AppSettings,
}

struct ScanCompletion {
    library: Option<Vec<LibraryMedia>>,
    message: String,
}

#[derive(Debug, Clone)]
struct PendingStreamResume {
    source: MediaSource,
    target: Duration,
}

impl Default for AppState {
    fn default() -> Self {
        Self::with_engine(Box::new(crystal_player_engine::MockEngine::new()))
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("navigation", &self.navigation)
            .field("status_message", &self.status_message)
            .field("queue_len", &self.queue.len())
            .field("active_lane", &self.active_lane)
            .field("playback", &self.engine.get_state())
            .field("library_len", &self.library_cache.len())
            .field("is_scanning", &self.scan_receiver.is_some())
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// Process composition entry: engine, settings, and optional dual library lanes.
    ///
    /// Concrete SQLite / libmpv construction belongs in `crystal-player-app`
    /// (or tests); this method only wires injected ports into the coordinator.
    pub fn bootstrap(
        engine: Box<dyn MediaEngine>,
        settings: AppSettings,
        library_lanes: Result<LibraryLanes, LibraryError>,
        media_scanner: Arc<dyn MediaScanner>,
        local_metadata: Arc<dyn LocalMediaMetadata>,
        engine_startup_notice: Option<String>,
    ) -> Self {
        let mut state = Self::with_engine(engine);
        state.media_scanner = media_scanner;
        state.local_metadata = local_metadata;
        state.settings = settings;
        state.navigation.navigate_to(state.settings.last_section);
        let _ = state.engine.set_volume(state.settings.volume);
        let _ = state.engine.set_muted(state.settings.is_muted);
        let _ = state.engine.set_speed(state.settings.playback_speed);
        if let Some(notice) = engine_startup_notice {
            state.status_message = Some(crate::status_messages::engine_startup_notice(
                state.settings.locale,
                notice,
            ));
        }
        match library_lanes {
            Ok((library, upsert_library)) => {
                state.attach_library_lanes(library, upsert_library);
                state.recover_captured_video_covers();
                state.enqueue_missing_video_thumbnails();
            }
            Err(error) => {
                warn!(%error, "media library unavailable at startup");
                if state.status_message.is_none() {
                    state.status_message = Some(crate::status_messages::user_error(
                        state.settings.locale,
                        &PlaybackCommandError::Library(error),
                    ));
                    state.status_is_error = true;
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
            stashed_queue: PlaybackQueue::new(),
            active_lane: QueueLane::Audio,
            status_message: None,
            status_is_error: false,
            auto_advanced_from: None,
            playing_item: None,
            library: None,
            media_scanner: Arc::new(NullMediaScanner),
            local_metadata: Arc::new(NullLocalMediaMetadata),
            library_cache: Vec::new(),
            history_cache: Vec::new(),
            library_view_cache: Arc::from([]),
            thumbnail_lookup_cache: HashMap::new(),
            history_view_cache: Arc::from([]),
            resume_positions: HashMap::new(),
            favorite_ids: HashSet::new(),
            library_message: None,
            scan_receiver: None,
            scan_cancel: None,
            scan_progress_shared: None,
            scan_progress: None,
            last_progress_autosave: None,
            last_autosaved_position: None,
            library_io: None,
            cache_reload_rx: None,
            video_target_pending: false,
            video_target_result: None,
            pending_load: None,
            pending_stream_resume: None,
            settings: AppSettings::default(),
        }
    }

    /// Returns a copy of the current user settings.
    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// Cover / probe port for background UI work (session-owned Arc).
    pub fn local_metadata(&self) -> Arc<dyn LocalMediaMetadata> {
        Arc::clone(&self.local_metadata)
    }

    fn persist_settings(&mut self) -> Result<(), PlaybackCommandError> {
        match self.settings.save() {
            Ok(()) => Ok(()),
            Err(error) => {
                warn!(%error, "failed to persist settings");
                Err(PlaybackCommandError::Settings(
                    crate::status_messages::settings_save_failed(self.settings.locale, &error),
                ))
            }
        }
    }

    /// Creates application state with injected media engine and library store,
    /// using no-op scan/metadata ports.
    ///
    /// This constructor is safe for UI tests that do not need filesystem work;
    /// use [`Self::with_engine_and_library_ports`] or [`Self::bootstrap`] when
    /// scanning / probing must be real. Port wiring must not depend on
    /// `cfg(test)` — integration tests compile this crate without that flag.
    pub fn with_engine_and_library(
        engine: Box<dyn MediaEngine>,
        library: Arc<dyn MediaLibrary>,
    ) -> Self {
        Self::with_engine_and_library_ports(
            engine,
            library,
            Arc::new(NullMediaScanner),
            Arc::new(NullLocalMediaMetadata),
        )
    }

    /// Creates application state with explicit library, scanner and metadata
    /// adapters. Composition roots and integration tests should use this rather
    /// than relying on test-only wiring.
    pub fn with_engine_and_library_ports(
        engine: Box<dyn MediaEngine>,
        library: Arc<dyn MediaLibrary>,
        media_scanner: Arc<dyn MediaScanner>,
        local_metadata: Arc<dyn LocalMediaMetadata>,
    ) -> Self {
        let mut state = Self::with_engine(engine);
        state.media_scanner = media_scanner;
        state.local_metadata = local_metadata;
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
            Arc::clone(&self.local_metadata),
        ));
        self.library = Some(library);
        self.reload_library_cache();
        self.restore_session_queue();
    }

    /// Existing video rows may predate thumbnail extraction (or their cached
    /// frame file may have been removed). Resolve only the missing thumbnails
    /// on the slow background lane; metadata and durations stay untouched.
    fn enqueue_missing_video_thumbnails(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        let mut upsert_paths = Vec::new();
        let mut thumbnail_paths = Vec::new();
        for media in &self.library_cache {
            if !has_video_extension(&media.source_path) || !media.source_path.is_file() {
                continue;
            }
            if media.duration.is_none() {
                // Older rows were scanned before video duration probing existed;
                // a full upsert backfills duration (and missing thumbnails).
                upsert_paths.push(media.source_path.clone());
            } else if !media.thumbnail.as_ref().is_some_and(|path| path.is_file()) {
                thumbnail_paths.push(media.source_path.clone());
            }
        }
        for path in upsert_paths {
            io.enqueue_upsert_paths(vec![path]);
        }
        for path in thumbnail_paths {
            io.enqueue_refresh_thumbnail(path);
        }
    }

    /// Restores previously captured `<hash>.capture.png` covers if a build
    /// overwrote the DB thumbnail with an automatic first-frame extraction.
    fn recover_captured_video_covers(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        for media in &self.library_cache {
            if !has_video_extension(&media.source_path) {
                continue;
            }
            let Some(capture) = self
                .local_metadata
                .prepare_video_capture_cover_path(&media.source_path)
            else {
                continue;
            };
            if capture.is_file() && media.thumbnail.as_deref() != Some(capture.as_path()) {
                io.enqueue_set_thumbnail(media.source_path.clone(), capture);
            }
        }
    }

    /// Updates the sticky playing-item cover after a background resolve.
    pub fn set_playing_thumbnail(&mut self, thumbnail: Option<PathBuf>) {
        if let Some(item) = self.playing_item.as_mut() {
            item.thumbnail = thumbnail.clone();
        }
        // Keep matching queue / library / history rows in sync so list thumbs
        // update as soon as the background cover resolve finishes.
        if let Some(path) = self.playing_file_path() {
            self.queue.set_thumbnail_for_file(&path, thumbnail.clone());
            self.stashed_queue
                .set_thumbnail_for_file(&path, thumbnail.clone());
            let key = normalize_library_path(&path);
            let mut library_changed = false;
            for media in &mut self.library_cache {
                if normalize_library_path(&media.source_path) == key {
                    media.thumbnail = thumbnail.clone();
                    library_changed = true;
                }
            }
            if library_changed {
                self.refresh_library_view_cache();
                self.refresh_history_view_cache();
            }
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
        self.settings.last_section = section;
    }

    /// Records the last windowed geometry / maximized state for the close-time
    /// settings save (the window is no longer reachable in `on_window_closed`).
    pub fn update_window_preferences(&mut self, geometry: Option<WindowGeometry>, maximized: bool) {
        if let Some(geometry) = geometry {
            self.settings.window_geometry = Some(geometry);
        }
        self.settings.window_maximized = maximized;
    }

    /// Best-effort settings flush invoked right before the window is closed.
    pub fn persist_settings_on_exit(&mut self) {
        if let Err(error) = self.settings.save() {
            warn!(%error, "failed to persist settings on exit");
        }
    }

    /// Copies engine-owned volume / mute / speed into the persisted settings
    /// snapshot without writing on every drag or key-repeat step.
    pub(super) fn remember_playback_preferences(&mut self) {
        self.settings.volume = self.engine.get_volume().clamp(MIN_VOLUME, MAX_VOLUME);
        self.settings.is_muted = self.engine.is_muted();
        self.settings.playback_speed = self
            .engine
            .get_speed()
            .clamp(MIN_PLAYBACK_SPEED, MAX_PLAYBACK_SPEED);
    }

    /// Sets the library status message shown on Library / History pages.
    pub fn set_library_message(&mut self, message: impl Into<String>) {
        self.library_message = Some(message.into());
    }

    /// Clears sticky library/history status copy (e.g. on section change).
    pub fn clear_library_message(&mut self) {
        self.library_message = None;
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
        self.status_is_error = false;
    }

    /// Stores a user-visible status message.
    pub fn set_status_message(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
        self.status_is_error = false;
    }

    /// Stores a user-visible error status (toast / banner treat as error).
    pub fn set_status_error(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
        self.status_is_error = true;
    }

    /// Whether the current status should be presented as an error.
    pub fn status_is_error(&self) -> bool {
        self.status_is_error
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

    /// Starts binding/clearing the native video target without waiting for the
    /// worker reply. Completion is exposed through `take_video_target_result`
    /// and `is_video_target_pending`, polled by `playback_snapshot`.
    pub fn begin_set_video_target(
        &mut self,
        target: Option<VideoTarget>,
    ) -> Result<(), PlaybackCommandError> {
        if self.video_target_pending || self.engine.has_pending_video_target() {
            return Err(EngineError::InvalidState(
                "previous video target update is still pending".into(),
            )
            .into());
        }
        self.engine.begin_set_video_target(target)?;
        self.video_target_pending = self.engine.has_pending_video_target();
        if !self.video_target_pending {
            // Mock/default engines apply synchronously and have no pending work.
            self.video_target_result = Some(Ok(()));
        }
        Ok(())
    }

    /// Whether an async video target update is still in flight.
    pub fn is_video_target_pending(&self) -> bool {
        self.video_target_pending || self.engine.has_pending_video_target()
    }

    /// Takes one completed async video target result, if the worker replied.
    pub fn take_video_target_result(&mut self) -> Option<Result<(), String>> {
        self.video_target_result.take()
    }

    fn poll_engine(&mut self) {
        self.engine.poll();
        self.poll_pending_load();
        if self.pending_stream_resume.is_some() {
            self.apply_saved_resume_position();
        }
        if let Some(result) = self.engine.poll_video_target() {
            self.video_target_pending = false;
            match result {
                Ok(()) => self.video_target_result = Some(Ok(())),
                Err(error) => {
                    warn!(%error, "video target update failed");
                    self.status_message = Some(crate::status_messages::video_embed_failed(
                        self.settings.locale,
                        &error,
                    ));
                    self.status_is_error = true;
                    self.video_target_result = Some(Err(error.to_string()));
                }
            }
        }
        if let Some(error) = self.engine.take_runtime_error() {
            self.status_message = Some(crate::status_messages::engine_runtime_error(
                self.settings.locale,
                error,
            ));
            self.status_is_error = true;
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
            queue_lane: self.active_lane,
            audio_queue_len: self.lane_len(QueueLane::Audio),
            video_queue_len: self.lane_len(QueueLane::Video),
            has_previous: self.queue_for_playback().has_previous(),
            has_next: self.queue_for_playback().has_next(),
            library: self.library_view_cache.clone(),
            history: self.history_view_cache.clone(),
            is_scanning: self.scan_receiver.is_some(),
            scan_progress: self.scan_progress.clone(),
            library_message: self.library_message.clone(),
            is_refreshing: self.cache_reload_rx.is_some()
                || self
                    .library_io
                    .as_ref()
                    .is_some_and(|io| io.has_pending_upserts() || io.has_pending_refresh())
                || self.video_target_pending
                || self.pending_load.is_some(),
            video_size: self.engine.video_size(),
            has_video_track: self.engine.has_video_track(),
            tracks: self.engine.tracks(),
            is_load_pending: self.pending_load.is_some(),
            settings: self.settings.clone(),
            display_title: self.current_display_title(),
        }
    }

    fn current_display_title(&self) -> String {
        let Some(media) = self.current_media_with_cover() else {
            return String::new();
        };
        // Count unique queue paths only — do not double-count the current media.
        let name_counts = count_file_names(self.queue.items().iter().map(|item| &item.source));
        display_title_for_source(&media.source, &media.title, &name_counts)
    }

    fn play_adjacent(&mut self, forward: bool) -> Result<(), PlaybackCommandError> {
        // Next/Prev always follow the playing lane, even while the UI browses
        // the other playlist tab — but resolve the destination before changing
        // the viewed lane so a missing next/previous item is a true no-op.
        let playback_lane = self
            .engine
            .current_media()
            .is_some()
            .then(|| self.lane_for_engine());
        let item = {
            let playback_queue = self.queue_for_playback();
            if forward {
                playback_queue.peek_next()?.clone()
            } else {
                playback_queue.peek_previous()?.clone()
            }
        };
        let previous_lane = self.active_lane;
        let switched_lane = playback_lane.is_some_and(|lane| lane != self.active_lane);
        if let Some(lane) = playback_lane {
            self.activate_lane(lane);
        }
        self.auto_advanced_from = None;
        // Load first so a failure leaves the queue selection unchanged.
        let result = self.begin_media_load(item, PendingLoadAction::PlayAdjacent { forward });
        if result.is_err() && switched_lane && self.pending_load.is_none() {
            self.activate_lane(previous_lane);
        }
        result
    }

    /// Engine snapshots omit cover paths and may only know the file-stem title;
    /// overlay metadata from the sticky playing item, selected queue row, and
    /// library thumbnail cache so the stage does not flash a placeholder when
    /// the queue row already has art.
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
        if media.thumbnail.is_none() {
            if let MediaSource::File(path) = &media.source {
                let key = normalize_library_path(path);
                if let Some(thumb) = self.thumbnail_lookup_cache.get(&key).cloned().flatten() {
                    media.thumbnail = Some(thumb);
                }
            }
        }
        Some(media)
    }
}

#[cfg(test)]
mod tests;
