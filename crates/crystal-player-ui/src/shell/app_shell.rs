//! Root GPUI view that hosts navigation, content, and playback controls.

use crate::components::navigation::{build_nav_item, sidebar};
use crate::components::player::{PlaybackControlHandlers, playback_controls};
use crate::platform::{VideoHost, parent_hwnd_from_window};
use crate::theme::Theme;
use crate::views::{LibraryFilter, LibrarySort, render_section};
use crystal_player_application::{
    AppState, LibraryScanScope, LocalMediaMetadata, MediaTrack, MediaTrackKind, NavigationSection,
    PlaybackCommand, QueueLane, VideoTarget, WindowGeometry, has_video_extension,
};
use crystal_player_common::resolve_demo_cover_path;
use gpui::{
    Bounds, ClickEvent, Context, ExternalPaths, FocusHandle, Focusable, IntoElement, KeyBinding,
    KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Point,
    Render, SharedString, Task, Window, div, point, prelude::*, px, size,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::warn;

use super::shortcuts::{
    CycleAudioTrack, CycleSpeedBackward, CycleSpeedForward, CycleSubtitleTrack, ExitFullscreen,
    GoFavorites, GoHistory, GoHome, GoLibrary, GoPlayer, GoPlaylist, GoSettings, PlayNext,
    PlayPrevious, SeekBackward, SeekForward, StopPlayback, ToggleFullscreen, ToggleMute,
    TogglePlayPause, VolumeDown, VolumeUp,
};

/// One floating status toast. Duplicate messages coalesce via `count`.
#[derive(Debug, Clone)]
pub(super) struct ToastItem {
    pub(super) id: u64,
    pub(super) message: String,
    pub(super) is_error: bool,
    pub(super) count: u32,
    pub(super) created_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VideoTargetRequest {
    Attach(u64),
    Detach,
}

/// Top-level Crystal Player shell.
pub struct AppShell {
    state: AppState,
    focus_handle: FocusHandle,
    url_draft: String,
    library_query: String,
    library_search_active: bool,
    library_search_selection: std::ops::Range<usize>,
    library_search_reversed: bool,
    library_search_marked_range: Option<std::ops::Range<usize>>,
    search_caret_visible: bool,
    search_caret_phase_start: Instant,
    search_caret_generation: u64,
    _search_caret_task: Task<()>,
    library_sort: LibrarySort,
    library_filter: LibraryFilter,
    progress_pump_active: bool,
    _progress_task: Task<()>,
    _folder_pick_task: Task<()>,
    _file_pick_task: Task<()>,
    _subtitle_pick_task: Task<()>,
    _cover_task: Task<()>,
    /// Progress / volume scrub geometry and explicit drag state.
    scrub: scrub::ScrubState,
    /// Library search field hit box — outside clicks blur; inside clicks do not.
    library_search_bounds: Option<Bounds<Pixels>>,
    /// Text canvas bounds inside the search field (for caret hit-testing / IME).
    library_search_text_bounds: Option<Bounds<Pixels>>,
    /// Horizontal scroll (logical px) so long queries keep the caret in view.
    library_search_scroll_x: f32,
    /// Previous immersive-chrome active flag (scrub clear + focus restore on hide).
    last_immersive_chrome_active: bool,
    /// After OS file/folder dialogs, restore shell key context on the next paint.
    restore_shell_focus: bool,
    /// Cover / probe port cloned from composed application state.
    local_metadata: Arc<dyn LocalMediaMetadata>,
    /// Per-path cover results for this app session (`None` = known miss).
    cover_cache: HashMap<std::path::PathBuf, Option<std::path::PathBuf>>,
    /// Path whose cover resolve task is currently running.
    cover_in_flight: Option<std::path::PathBuf>,
    /// Windows child HWND that libmpv paints into (Phase 5.2).
    video_host: Option<VideoHost>,
    /// Last layout bounds reported by the Player artwork / video panel.
    video_host_bounds: Option<Bounds<Pixels>>,
    /// Whether the engine currently has a video target attached.
    video_target_attached: bool,
    /// Last HWND successfully passed to `SetVideoTarget`.
    video_attached_hwnd: Option<u64>,
    /// After a failed attach, skip further attempts until media/host resets.
    video_attach_latched_failure: bool,
    /// Pending non-blocking video target request (attach HWND or detach).
    video_target_request: Option<VideoTargetRequest>,
    /// After a failed detach, skip retries until Player is shown again.
    video_detach_latched_failure: bool,
    /// Last observed fullscreen flag — used to hide the HWND during jumps.
    last_window_fullscreen: Option<bool>,
    /// Last observed window size (logical) — same purpose for maximize/restore.
    last_window_size: Option<(f32, f32)>,
    /// Last non-maximized window bounds seen while windowed.
    last_windowed_bounds: Option<Bounds<Pixels>>,
    /// Last known maximized state (persisted on close).
    last_window_maximized: bool,
    /// Frames to keep the embed plate hidden after a chrome size jump so the
    /// next show lands on the settled stage rect (no top-left morph).
    video_geometry_settle: u8,
    /// Immersive fullscreen: target visibility for the bottom transport strip.
    immersive_chrome_target: bool,
    /// Eased-free 0..1 progress used for BOTH strip opacity and cutout height,
    /// so controls and their revealed video area always move in lockstep.
    immersive_chrome_progress: f32,
    /// Spring velocity for the immersive bar slide.
    immersive_chrome_velocity: f32,
    /// Generation id cancels a stale tween loop when hover flips mid-fade.
    immersive_chrome_generation: u64,
    _immersive_chrome_task: Task<()>,
    toasts: Vec<ToastItem>,
    next_toast_id: u64,
    toast_overflow: u32,
    last_seen_status: Option<String>,
    /// Last painted bounds of the fullscreen toast stack (for right-sized HWND cutout).
    toast_bounds: Option<Bounds<Pixels>>,
    /// Dismisses expired toasts; replaced whenever the toast set changes.
    _toast_dismiss_task: Task<()>,
    /// When the current media load became pending (UI gate for cancel reveal).
    load_pending_since: Option<Instant>,
}

/// Delay before the cancel-load control appears on a slow pending load.
const CANCEL_LOAD_REVEAL_AFTER: Duration = Duration::from_secs(3);

impl AppShell {
    /// Creates a shell around already-composed application state.
    pub fn new(state: AppState, cx: &mut Context<Self>) -> Self {
        let last_windowed_bounds = state.settings().window_geometry.map(|geometry| Bounds {
            origin: point(px(geometry.x), px(geometry.y)),
            size: size(px(geometry.width), px(geometry.height)),
        });
        let last_window_maximized = state.settings().window_maximized;
        let local_metadata = state.local_metadata();
        Self {
            state,
            focus_handle: cx.focus_handle(),
            url_draft: String::new(),
            library_query: String::new(),
            library_search_active: false,
            library_search_selection: 0..0,
            library_search_reversed: false,
            library_search_marked_range: None,
            search_caret_visible: false,
            search_caret_phase_start: Instant::now(),
            search_caret_generation: 0,
            _search_caret_task: Task::ready(()),
            library_sort: LibrarySort::Default,
            library_filter: LibraryFilter::All,
            progress_pump_active: false,
            _progress_task: Task::ready(()),
            _folder_pick_task: Task::ready(()),
            _file_pick_task: Task::ready(()),
            _subtitle_pick_task: Task::ready(()),
            _cover_task: Task::ready(()),
            scrub: scrub::ScrubState::default(),
            library_search_bounds: None,
            library_search_text_bounds: None,
            library_search_scroll_x: 0.0,
            last_immersive_chrome_active: false,
            restore_shell_focus: false,
            local_metadata,
            cover_cache: HashMap::new(),
            cover_in_flight: None,
            video_host: None,
            video_host_bounds: None,
            video_target_attached: false,
            video_attached_hwnd: None,
            video_attach_latched_failure: false,
            video_target_request: None,
            video_detach_latched_failure: false,
            last_window_fullscreen: None,
            last_window_size: None,
            last_windowed_bounds,
            last_window_maximized,
            video_geometry_settle: 0,
            immersive_chrome_target: false,
            immersive_chrome_progress: 0.0,
            immersive_chrome_velocity: 0.0,
            immersive_chrome_generation: 0,
            _immersive_chrome_task: Task::ready(()),
            toasts: Vec::new(),
            next_toast_id: 1,
            toast_overflow: 0,
            last_seen_status: None,
            toast_bounds: None,
            _toast_dismiss_task: Task::ready(()),
            load_pending_since: None,
        }
    }

    /// Tracks load-pending start so the cancel control can wait for a delay.
    pub(super) fn sync_load_pending_since(&mut self, is_load_pending: bool) {
        if is_load_pending {
            if self.load_pending_since.is_none() {
                self.load_pending_since = Some(Instant::now());
            }
        } else {
            self.load_pending_since = None;
        }
    }

    /// Whether the cancel-load control should be visible for the current pending load.
    pub(super) fn show_cancel_load(&self) -> bool {
        self.load_pending_since
            .is_some_and(|since| since.elapsed() >= CANCEL_LOAD_REVEAL_AFTER)
    }

    /// Registers global playback keybindings on the application.
    pub fn bind_keys(cx: &mut gpui::App) {
        cx.bind_keys([
            KeyBinding::new("space", TogglePlayPause, Some("CrystalPlayerShell")),
            KeyBinding::new("left", SeekBackward, Some("CrystalPlayerShell")),
            KeyBinding::new("right", SeekForward, Some("CrystalPlayerShell")),
            KeyBinding::new("up", VolumeUp, Some("CrystalPlayerShell")),
            KeyBinding::new("down", VolumeDown, Some("CrystalPlayerShell")),
            KeyBinding::new("m", ToggleMute, Some("CrystalPlayerShell")),
            KeyBinding::new("s", StopPlayback, Some("CrystalPlayerShell")),
            KeyBinding::new("n", PlayNext, Some("CrystalPlayerShell")),
            KeyBinding::new("p", PlayPrevious, Some("CrystalPlayerShell")),
            KeyBinding::new("f", ToggleFullscreen, Some("CrystalPlayerShell")),
            // Escape is a safety exit: keep it global so it works even if a
            // focused button in immersive fullscreen changes the key context.
            KeyBinding::new("escape", ExitFullscreen, None),
            KeyBinding::new("]", CycleSpeedForward, Some("CrystalPlayerShell")),
            KeyBinding::new("[", CycleSpeedBackward, Some("CrystalPlayerShell")),
            KeyBinding::new("a", CycleAudioTrack, Some("CrystalPlayerShell")),
            KeyBinding::new("v", CycleSubtitleTrack, Some("CrystalPlayerShell")),
            KeyBinding::new("alt-1", GoHome, None),
            KeyBinding::new("alt-2", GoPlayer, None),
            KeyBinding::new("alt-3", GoLibrary, None),
            KeyBinding::new("alt-4", GoPlaylist, None),
            KeyBinding::new("alt-5", GoHistory, None),
            KeyBinding::new("alt-6", GoFavorites, None),
            KeyBinding::new("alt-7", GoSettings, None),
        ]);
    }

    fn ensure_progress_pump(&mut self, cx: &mut Context<Self>) {
        if self.progress_pump_active {
            return;
        }
        let snapshot = self.state.playback_snapshot();
        let fullscreen = self.last_window_fullscreen == Some(true);
        if !snapshot.is_playing()
            && !snapshot.is_scanning
            && !snapshot.is_refreshing
            && !snapshot.is_load_pending
            && !fullscreen
        {
            return;
        }

        self.progress_pump_active = true;
        self._progress_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;

                let keep_going = this
                    .update(cx, |this, cx| {
                        let snapshot = this.state.playback_snapshot();
                        // Auto-advance happens inside playback_snapshot; re-arm
                        // cover resolve for the newly selected local file.
                        this.schedule_cover_resolve(cx);
                        let keep_going = snapshot.is_playing()
                            || snapshot.is_scanning
                            || snapshot.is_refreshing
                            || snapshot.is_load_pending
                            || this.last_window_fullscreen == Some(true);
                        if !keep_going {
                            this.progress_pump_active = false;
                        }
                        cx.notify();
                        keep_going
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        });
    }

    fn dispatch(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        self.dispatch_inner(command, true, cx);
    }

    /// Seek / volume scrub: skip cover scheduling and heavy side effects.
    fn dispatch_scrub(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        self.dispatch_inner(command, false, cx);
    }

    fn dispatch_inner(
        &mut self,
        command: PlaybackCommand,
        resolve_cover: bool,
        cx: &mut Context<Self>,
    ) {
        self.reset_status_toast_tracking();
        if let Err(error) = self.state.dispatch_playback(command) {
            warn!(error = %error, "playback command failed");
        }
        self.sync_status_toast(cx);
        self.ensure_progress_pump(cx);
        if resolve_cover {
            self.schedule_cover_resolve(cx);
        }
        cx.notify();
    }

    fn is_library_search_typing(&self) -> bool {
        self.library_search_active && self.state.current_section() == NavigationSection::Library
    }

    fn begin_library_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.library_search_active {
            self.prepare_library_search_input(window);
            self.start_library_search_caret_blink(cx);
        }
        self.library_search_active = true;
        cx.focus_self(window);
        cx.notify();
    }

    fn clear_library_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library_query.clear();
        self.finish_library_search_input(window, cx);
        cx.focus_self(window);
    }

    /// Shared navigation path: scrub clear on transport remount, blur sticky
    /// search when leaving Library, restore shell key context focus.
    pub(super) fn navigate_shell(
        &mut self,
        section: NavigationSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_player = self.state.current_section() == NavigationSection::Player;
        let will_player = section == NavigationSection::Player;
        if was_player != will_player {
            self.clear_track_scrub_state();
        }
        if section != NavigationSection::Library && self.library_search_active {
            self.blur_library_search(window);
        }
        let previous = self.state.current_section();
        self.state.navigate_to(section);
        // Drop sticky Library/History banners when leaving those pages so they
        // do not reappear later; keep them on same-page re-clicks and while
        // moving Library ↔ History (both surfaces show the banner).
        if previous != section {
            let leaving_banner = matches!(
                previous,
                NavigationSection::Library | NavigationSection::History
            );
            let staying_on_banner = matches!(
                section,
                NavigationSection::Library | NavigationSection::History
            );
            if leaving_banner && !staying_on_banner {
                self.state.clear_library_message();
            }
        }
        cx.focus_self(window);
        cx.notify();
    }

    fn cycle_library_sort(&mut self, cx: &mut Context<Self>) {
        self.library_sort = self.library_sort.next();
        self.library_search_active = false;
        self.library_search_reversed = false;
        self.library_search_marked_range = None;
        cx.notify();
    }

    fn set_library_filter(&mut self, filter: LibraryFilter, cx: &mut Context<Self>) {
        self.library_filter = filter;
        self.library_search_active = false;
        self.library_search_reversed = false;
        self.library_search_marked_range = None;
        cx.notify();
    }

    /// Handles editing/navigation keys for the inline Library search field.
    ///
    /// Printable text (including Chinese IME composition and commits) is
    /// delivered by GPUI to `EntityInputHandler` via WM_CHAR/WM_IME, so this
    /// listener must not insert `key_char` again (that would duplicate Latin
    /// input and bypass the IME).
    fn handle_library_search_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_library_search_typing() {
            return;
        }
        let keystroke = &event.keystroke;
        if keystroke.modifiers.alt || keystroke.modifiers.platform {
            return;
        }
        let key = keystroke.key.as_str();
        if keystroke.modifiers.control {
            match key {
                "v" => self.library_search_paste(window, cx),
                "a" => self.library_search_select_all(window, cx),
                "c" => self.library_search_copy(cx),
                "x" => self.library_search_cut(window, cx),
                _ => {}
            }
            return;
        }
        let shift = keystroke.modifiers.shift;
        match key {
            "escape" => {
                // Blur only — clearing a long filter via Esc is too easy to undo.
                self.finish_library_search_input(window, cx);
            }
            "enter" => {
                self.library_search_active = false;
                self.finish_library_search_input(window, cx);
            }
            "backspace" => {
                self.library_search_backspace(window, cx);
            }
            "delete" => {
                self.library_search_delete(window, cx);
            }
            "left" => {
                if shift {
                    self.library_search_select_to(
                        self.library_search_previous_boundary(),
                        window,
                        cx,
                    );
                } else if self.library_search_selection.is_empty() {
                    let offset = self.library_search_previous_boundary();
                    self.library_search_move_to(offset, window, cx);
                } else {
                    let offset = self.library_search_selection.start;
                    self.library_search_move_to(offset, window, cx);
                }
            }
            "right" => {
                if shift {
                    self.library_search_select_to(
                        self.library_search_next_boundary_offset(),
                        window,
                        cx,
                    );
                } else if self.library_search_selection.is_empty() {
                    let offset = self.library_search_next_boundary_offset();
                    self.library_search_move_to(offset, window, cx);
                } else {
                    let offset = self.library_search_selection.end;
                    self.library_search_move_to(offset, window, cx);
                }
            }
            "home" => {
                if shift {
                    self.library_search_select_to(0, window, cx);
                } else {
                    self.library_search_move_to(0, window, cx);
                }
            }
            "end" => {
                if shift {
                    self.library_search_select_to(self.library_query.len(), window, cx);
                } else {
                    let end = self.library_query.len();
                    self.library_search_move_to(end, window, cx);
                }
            }
            _ => {}
        }
    }

    /// Tracks non-fullscreen window geometry for the close-time settings save.
    pub(super) fn track_window_for_persistence(&mut self, window: &Window) {
        if window.is_fullscreen() {
            return;
        }
        let maximized = window.is_maximized();
        self.last_window_maximized = maximized;
        if !maximized {
            self.last_windowed_bounds = Some(window.bounds());
        }
    }

    /// Captures window geometry/preferences before close and flushes settings.
    pub fn record_window_for_persistence(&mut self, window: &Window) {
        self.track_window_for_persistence(window);
        let geometry = self.last_windowed_bounds.map(|bounds| WindowGeometry {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        });
        self.state
            .update_window_preferences(geometry, self.last_window_maximized);
        self.state.persist_settings_on_exit();
    }

    fn schedule_cover_resolve(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.state.playing_file_path() else {
            return;
        };
        if self.state.playing_has_thumbnail() {
            return;
        }
        if self.cover_in_flight.as_ref() == Some(&path) {
            return;
        }
        if let Some(cached) = self.cover_cache.get(&path).cloned() {
            if cached.is_some() {
                // A previous play of the same path resolved this cover; the
                // fresh MediaItem loses its thumbnail, so re-apply it here.
                self.state.set_playing_thumbnail(cached);
            }
            return;
        }
        // Mark before spawn so scrub/dispatch storms do not re-enter lofty.
        self.cover_in_flight = Some(path.clone());
        let metadata = Arc::clone(&self.local_metadata);
        self._cover_task = cx.spawn(async move |this, cx| {
            let path_for_work = path.clone();
            let thumbnail = cx
                .background_executor()
                .spawn(async move {
                    let resolved = metadata.resolve_cover_path(&path_for_work);
                    if resolved.is_some() {
                        return resolved;
                    }
                    // Audio without embedded/sidecar art uses the branded sound cover.
                    if !has_video_extension(&path_for_work) {
                        resolve_demo_cover_path()
                    } else {
                        None
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.cover_cache.insert(path.clone(), thumbnail.clone());
                if this.cover_in_flight.as_ref() == Some(&path) {
                    this.cover_in_flight = None;
                }
                if this.state.playing_file_path().as_ref() == Some(&path) {
                    this.state.set_playing_thumbnail(thumbnail);
                    cx.notify();
                }
            });
        });
    }

    fn seek_from_position(
        &mut self,
        position: Point<Pixels>,
        throttle: bool,
        dragging: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.scrub.resolve_progress(
            position,
            self.state.engine_duration(),
            throttle,
            Instant::now(),
            dragging,
        ) else {
            return;
        };
        self.dispatch_scrub(PlaybackCommand::Seek(target), cx);
    }

    fn volume_from_position(
        &mut self,
        position: Point<Pixels>,
        dragging: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(volume) = self.scrub.resolve_volume(position, dragging) else {
            return;
        };
        self.dispatch_scrub(PlaybackCommand::SetVolume(volume), cx);
    }

    /// Drops progress / volume scrub geometry and in-flight pointer state.
    ///
    /// Fullscreen and maximize remount the transport at new coordinates; keeping
    /// a prior pointer or drag would remap onto the new track and often clamp to
    /// 100% volume / end-of-media.
    pub(super) fn clear_track_scrub_state(&mut self) {
        self.scrub.clear();
    }

    /// Applies a scrub release: pure clicks already acted on mouse-down; real
    /// drags settle once more with mid-drag hit rules (vertical drift OK).
    fn apply_scrub_release(&mut self, release: scrub::ScrubRelease, cx: &mut Context<Self>) {
        if !release.should_settle {
            return;
        }
        match release.target {
            scrub::ScrubTarget::Progress => {
                self.seek_from_position(release.position, false, true, cx);
            }
            scrub::ScrubTarget::Volume => {
                self.volume_from_position(release.position, true, cx);
            }
        }
    }

    /// Global pointer move handler for an active scrub. Registered as a window
    /// listener during paint, so it still runs when the pointer is over the
    /// occluding immersive strip (where the root div is not the hovered hitbox).
    pub(super) fn handle_scrub_pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button != Some(MouseButton::Left) {
            if let Some(release) = self.scrub.release_lost_capture() {
                self.apply_scrub_release(release, cx);
            }
            return;
        }
        match self.scrub.active_target() {
            Some(scrub::ScrubTarget::Progress) => {
                self.scrub.note_move(event.position);
                self.seek_from_position(event.position, true, true, cx);
            }
            Some(scrub::ScrubTarget::Volume) => {
                self.scrub.note_move(event.position);
                self.volume_from_position(event.position, true, cx);
            }
            None => {}
        }
    }

    /// Global pointer release handler paired with [`Self::handle_scrub_pointer_move`].
    pub(super) fn handle_scrub_pointer_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if let Some(release) = self.scrub.release_at(event.position) {
            self.apply_scrub_release(release, cx);
        }
    }

    fn apply_progress_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if let Some(position) = self.scrub.apply_progress_bounds(bounds) {
            self.seek_from_position(position, false, false, cx);
        }
    }

    fn apply_volume_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if let Some(position) = self.scrub.apply_volume_bounds(bounds) {
            self.volume_from_position(position, false, cx);
        }
    }

    pub(super) fn apply_library_search_bounds(&mut self, bounds: Bounds<Pixels>) {
        self.library_search_bounds = Some(bounds);
    }

    fn begin_open_files(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from(crate::i18n::PROMPT_OPEN_FILES())),
        });
        self._file_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| {
                this.restore_shell_focus = true;
                match outcome {
                    Ok(Ok(Some(paths))) => {
                        this.dispatch(PlaybackCommand::OpenPaths(paths), cx);
                    }
                    Ok(Ok(None)) => cx.notify(),
                    Ok(Err(error)) => {
                        this.state
                            .set_library_message(crate::i18n::file_picker_failed(error));
                        cx.notify();
                    }
                    Err(_canceled) => cx.notify(),
                }
            });
        });
    }

    fn begin_add_subtitle_file(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(crate::i18n::PROMPT_ADD_SUBTITLE())),
        });
        self._subtitle_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| {
                this.restore_shell_focus = true;
                match outcome {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.dispatch(PlaybackCommand::AddSubtitleFile(path), cx);
                        }
                    }
                    Ok(Ok(None)) => cx.notify(),
                    Ok(Err(error)) => {
                        this.state
                            .set_library_message(crate::i18n::file_picker_failed(error));
                        cx.notify();
                    }
                    Err(_) => cx.notify(),
                }
            });
        });
    }

    /// Accepts files dragged from Explorer / another application and opens
    /// them through the same validated `OpenPaths` pipeline as the file picker.
    pub fn open_dropped_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let paths = paths.paths().to_vec();
        if !paths.is_empty() {
            self.dispatch(PlaybackCommand::OpenPaths(paths), cx);
        }
    }

    /// Opens files passed on the command line (also the OS file-association
    /// entry point) through the normal validated OpenPaths pipeline.
    pub fn open_startup_paths(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if !paths.is_empty() {
            self.dispatch(PlaybackCommand::OpenPaths(paths), cx);
        }
    }

    fn begin_choose_folder(&mut self, cx: &mut Context<Self>) {
        if this_is_scanning(&mut self.state) {
            self.state
                .set_library_message(crate::i18n::scan_already_running());
            cx.notify();
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from(crate::i18n::PROMPT_CHOOSE_FOLDER())),
        });
        self._folder_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| {
                this.restore_shell_focus = true;
                match outcome {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.dispatch(
                                PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(path)),
                                cx,
                            );
                        }
                    }
                    Ok(Ok(None)) => cx.notify(),
                    Ok(Err(error)) => {
                        this.state
                            .set_library_message(crate::i18n::file_picker_failed(error));
                        cx.notify();
                    }
                    Err(_canceled) => cx.notify(),
                }
            });
        });
    }

    fn cycle_audio_track(&mut self, cx: &mut Context<Self>) {
        let tracks = self.state.playback_snapshot().tracks;
        if let Some(track_id) = next_audio_track_id(&tracks) {
            self.dispatch(PlaybackCommand::SelectAudioTrack(track_id), cx);
        }
    }

    fn cycle_subtitle_track(&mut self, cx: &mut Context<Self>) {
        let tracks = self.state.playback_snapshot().tracks;
        if let Some(selection) = next_subtitle_track_selection(&tracks) {
            self.dispatch(PlaybackCommand::SelectSubtitleTrack(selection), cx);
        }
    }
}

fn this_is_scanning(state: &mut AppState) -> bool {
    state.playback_snapshot().is_scanning
}

fn next_audio_track_id(tracks: &[MediaTrack]) -> Option<i64> {
    let ids: Vec<i64> = tracks
        .iter()
        .filter(|track| track.kind == MediaTrackKind::Audio)
        .map(|track| track.id)
        .collect();
    if ids.len() < 2 {
        return None;
    }
    let current = tracks
        .iter()
        .find(|track| track.kind == MediaTrackKind::Audio && track.selected)
        .and_then(|track| ids.iter().position(|id| *id == track.id))
        .unwrap_or(0);
    Some(ids[(current + 1) % ids.len()])
}

fn next_subtitle_track_selection(tracks: &[MediaTrack]) -> Option<Option<i64>> {
    let ids: Vec<i64> = tracks
        .iter()
        .filter(|track| track.kind == MediaTrackKind::Subtitle)
        .map(|track| track.id)
        .collect();
    if ids.is_empty() {
        return None;
    }
    let current = tracks
        .iter()
        .find(|track| track.kind == MediaTrackKind::Subtitle && track.selected)
        .and_then(|track| ids.iter().position(|id| *id == track.id));
    match current {
        None => Some(Some(ids[0])),
        Some(index) => Some(ids.get(index + 1).copied()),
    }
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Drop for AppShell {
    fn drop(&mut self) {
        // `window.remove_window()` from the custom caption does not go through
        // the platform should-close hook, so flush on entity drop as well.
        let geometry = self.last_windowed_bounds.map(|bounds| WindowGeometry {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        });
        self.state
            .update_window_preferences(geometry, self.last_window_maximized);
        self.state.persist_settings_on_exit();
        self.state.cancel_pending_load();
        // Detach libmpv from the child HWND before destroying it.
        let _ = self.detach_video_target();
        self.video_host = None;
    }
}

mod chrome;
mod content_handlers;
mod render;
mod scrub;
mod search_input;
mod toast;
mod video;

#[cfg(test)]
mod tests {
    use super::{next_audio_track_id, next_subtitle_track_selection};
    use crystal_player_application::{MediaTrack, MediaTrackKind};

    fn track(id: i64, kind: MediaTrackKind, selected: bool) -> MediaTrack {
        MediaTrack {
            id,
            kind,
            title: None,
            language: None,
            codec: None,
            selected,
            external: false,
        }
    }

    #[test]
    fn should_cycle_audio_track_and_preserve_single_track_noop() {
        let audio = [
            track(1, MediaTrackKind::Audio, false),
            track(2, MediaTrackKind::Audio, true),
            track(3, MediaTrackKind::Audio, false),
            track(4, MediaTrackKind::Subtitle, true),
        ];
        assert_eq!(next_audio_track_id(&audio), Some(3));
        assert_eq!(next_audio_track_id(&audio[..1]), None);
        assert_eq!(next_audio_track_id(&audio[3..]), None);
    }

    #[test]
    fn should_cycle_subtitles_off_to_first_to_off() {
        let mut tracks = vec![
            track(10, MediaTrackKind::Subtitle, false),
            track(11, MediaTrackKind::Subtitle, false),
        ];
        assert_eq!(next_subtitle_track_selection(&tracks), Some(Some(10)));
        tracks[0].selected = true;
        assert_eq!(next_subtitle_track_selection(&tracks), Some(Some(11)));
        tracks[0].selected = false;
        tracks[1].selected = true;
        assert_eq!(next_subtitle_track_selection(&tracks), Some(None));
        assert_eq!(next_subtitle_track_selection(&[]), None);
    }
}
