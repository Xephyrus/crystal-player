//! Root GPUI view that hosts navigation, content, and playback controls.

use crate::components::navigation::{build_nav_item, sidebar};
use crate::components::player::{PlaybackControlHandlers, playback_controls};
use crate::platform::{VideoHost, parent_hwnd_from_window};
use crate::theme::Theme;
use crate::views::{ContentHandlers, render_section};
use crystal_player_application::{
    AppState, LibraryScanScope, NavigationSection, PlaybackCommand, VideoTarget, resolve_cover_path,
};
use gpui::{
    Bounds, ClickEvent, Context, FocusHandle, Focusable, IntoElement, KeyBinding, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Point, Render,
    SharedString, Task, Window, div, prelude::*,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tracing::warn;

use super::shortcuts::{
    CycleSpeedBackward, CycleSpeedForward, PlayNext, PlayPrevious, SeekBackward, SeekForward,
    StopPlayback, ToggleFullscreen, ToggleMute, TogglePlayPause, VolumeDown, VolumeUp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackDrag {
    Progress,
    Volume,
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
    progress_pump_active: bool,
    _progress_task: Task<()>,
    _folder_pick_task: Task<()>,
    _file_pick_task: Task<()>,
    _cover_task: Task<()>,
    progress_bounds: Option<Bounds<Pixels>>,
    volume_bounds: Option<Bounds<Pixels>>,
    track_drag: Option<TrackDrag>,
    /// Last pointer position observed while the primary button was held.
    drag_last_position: Option<Point<Pixels>>,
    /// Seek/volume click that arrived before the track canvas reported bounds.
    pending_progress_pointer: Option<Point<Pixels>>,
    pending_volume_pointer: Option<Point<Pixels>>,
    last_seek_at: Option<Instant>,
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
}

impl AppShell {
    /// Creates a shell with freshly initialized application state.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            state: AppState::new(),
            focus_handle: cx.focus_handle(),
            url_draft: String::new(),
            progress_pump_active: false,
            _progress_task: Task::ready(()),
            _folder_pick_task: Task::ready(()),
            _file_pick_task: Task::ready(()),
            _cover_task: Task::ready(()),
            progress_bounds: None,
            volume_bounds: None,
            track_drag: None,
            drag_last_position: None,
            pending_progress_pointer: None,
            pending_volume_pointer: None,
            last_seek_at: None,
            cover_cache: HashMap::new(),
            cover_in_flight: None,
            video_host: None,
            video_host_bounds: None,
            video_target_attached: false,
            video_attached_hwnd: None,
            video_attach_latched_failure: false,
            video_target_request: None,
            video_detach_latched_failure: false,
        }
    }

    /// Registers global playback keybindings on the application.
    pub fn bind_keys(cx: &mut gpui::App) {
        cx.bind_keys([
            KeyBinding::new("space", TogglePlayPause, None),
            KeyBinding::new("left", SeekBackward, None),
            KeyBinding::new("right", SeekForward, None),
            KeyBinding::new("up", VolumeUp, None),
            KeyBinding::new("down", VolumeDown, None),
            KeyBinding::new("m", ToggleMute, None),
            KeyBinding::new("s", StopPlayback, None),
            KeyBinding::new("n", PlayNext, None),
            KeyBinding::new("p", PlayPrevious, None),
            KeyBinding::new("f", ToggleFullscreen, None),
            KeyBinding::new("]", CycleSpeedForward, None),
            KeyBinding::new("[", CycleSpeedBackward, None),
        ]);
    }

    fn ensure_progress_pump(&mut self, cx: &mut Context<Self>) {
        if self.progress_pump_active {
            return;
        }
        let snapshot = self.state.playback_snapshot();
        if !snapshot.is_playing() && !snapshot.is_scanning && !snapshot.is_refreshing {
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
                        let keep_going =
                            snapshot.is_playing() || snapshot.is_scanning || snapshot.is_refreshing;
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
        if let Err(error) = self.state.dispatch_playback(command) {
            warn!(error = %error, "playback command failed");
        }
        self.ensure_progress_pump(cx);
        if resolve_cover {
            self.schedule_cover_resolve(cx);
        }
        cx.notify();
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
        self._cover_task = cx.spawn(async move |this, cx| {
            let path_for_work = path.clone();
            let thumbnail = cx
                .background_executor()
                .spawn(async move { resolve_cover_path(&path_for_work) })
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
        bounds: Option<Bounds<Pixels>>,
        position: Point<Pixels>,
        throttle: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = bounds else {
            // First paint may not have reported canvas bounds yet; apply when
            // on_bounds arrives with this pointer retained.
            self.pending_progress_pointer = Some(position);
            return;
        };
        self.pending_progress_pointer = None;
        let Some(duration) = self.state.engine_duration() else {
            return;
        };
        if throttle
            && self
                .last_seek_at
                .is_some_and(|at| at.elapsed() < Duration::from_millis(80))
        {
            return;
        }
        let ratio = track_ratio(bounds, position);
        let target = Duration::from_secs_f64(duration.as_secs_f64() * f64::from(ratio));
        self.last_seek_at = Some(Instant::now());
        self.dispatch_scrub(PlaybackCommand::Seek(target), cx);
    }

    fn volume_from_position(
        &mut self,
        bounds: Option<Bounds<Pixels>>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = bounds else {
            self.pending_volume_pointer = Some(position);
            return;
        };
        self.pending_volume_pointer = None;
        let volume = track_ratio(bounds, position);
        self.dispatch_scrub(PlaybackCommand::SetVolume(volume), cx);
    }

    fn apply_progress_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.progress_bounds = Some(bounds);
        if let Some(position) = self.pending_progress_pointer.take() {
            self.seek_from_position(Some(bounds), position, false, cx);
        }
    }

    fn apply_volume_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.volume_bounds = Some(bounds);
        if let Some(position) = self.pending_volume_pointer.take() {
            self.volume_from_position(Some(bounds), position, cx);
        }
    }

    /// Records Player video-host layout bounds; notifies only when they change.
    fn apply_video_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if self.video_host_bounds == Some(bounds) {
            return;
        }
        self.video_host_bounds = Some(bounds);
        cx.notify();
    }

    /// Consumes one completed async video-target update and updates shell state.
    fn handle_video_target_result(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.state.take_video_target_result() else {
            return;
        };
        let Some(request) = self.video_target_request.take() else {
            return;
        };
        match (request, result) {
            (VideoTargetRequest::Attach(hwnd), Ok(())) => {
                self.video_target_attached = true;
                self.video_attached_hwnd = Some(hwnd);
                self.video_attach_latched_failure = false;
            }
            (VideoTargetRequest::Attach(_), Err(error)) => {
                warn!(%error, "SetVideoTarget failed");
                self.state
                    .set_library_message(format!("Video embed failed: {error}"));
                self.video_target_attached = false;
                self.video_attached_hwnd = None;
                self.video_attach_latched_failure = true;
                // Drop the just-created black child; Player falls back to cover art.
                self.video_host = None;
                cx.notify();
            }
            (VideoTargetRequest::Detach, Ok(())) => {
                self.video_target_attached = false;
                self.video_attached_hwnd = None;
                self.video_detach_latched_failure = false;
            }
            (VideoTargetRequest::Detach, Err(error)) => {
                warn!(%error, "clear video target failed");
                self.video_detach_latched_failure = true;
            }
        }
    }

    /// Enqueues one non-blocking attach/detach request on the engine.
    fn request_video_target(&mut self, request: VideoTargetRequest, cx: &mut Context<Self>) {
        let target = match request {
            VideoTargetRequest::Attach(hwnd) => Some(VideoTarget {
                window_handle: hwnd,
            }),
            VideoTargetRequest::Detach => None,
        };
        self.video_target_request = Some(request);
        if let Err(error) = self.state.begin_set_video_target(target) {
            self.video_target_request = None;
            warn!(%error, "begin video target update failed");
            match request {
                VideoTargetRequest::Attach(_) => {
                    self.state
                        .set_library_message(format!("Video embed failed: {error}"));
                    self.video_target_attached = false;
                    self.video_attached_hwnd = None;
                    self.video_attach_latched_failure = true;
                    self.video_host = None;
                    cx.notify();
                }
                VideoTargetRequest::Detach => {
                    self.video_detach_latched_failure = true;
                }
            }
            return;
        }
        self.handle_video_target_result(cx);
        if self.video_target_request.is_some() {
            // A pending worker reply must keep the pump/render polling even when
            // playback is paused or idle and no other pump condition holds.
            cx.notify();
        }
    }

    /// Creates / moves / shows the HWND host and queues target updates.
    ///
    /// `has_video` comes from the already-built snapshot so we do not call
    /// `playback_snapshot()` twice per paint. Attach/detach requests are
    /// non-blocking (even MPV's reply is polled in `handle_video_target_result`);
    /// geometry updates use cached `MoveWindow` only.
    fn sync_video_host(&mut self, window: &Window, has_video: bool, cx: &mut Context<Self>) {
        let on_player = self.state.current_section() == NavigationSection::Player;
        let scale = window.scale_factor();
        if !has_video {
            self.video_attach_latched_failure = false;
            if self.video_target_request.is_none()
                && !self.video_detach_latched_failure
                && (self.video_target_attached || self.video_attached_hwnd.is_some())
            {
                self.request_video_target(VideoTargetRequest::Detach, cx);
            }
            if self.video_target_request.is_none()
                && !self.video_target_attached
                && self.video_attached_hwnd.is_none()
            {
                self.video_host = None;
            } else if let (Some(host), Some(bounds)) =
                (self.video_host.as_mut(), self.video_host_bounds)
            {
                // A pending / failed detach must never cover other pages.
                if let Err(error) = host.set_bounds(bounds, scale, false) {
                    warn!(%error, "failed to hide video host during detach");
                }
            }
            return;
        }
        if !on_player {
            // Leaving Player only hides the host; keep the engine target bound
            // so returning can show the same video surface without re-init.
            self.video_attach_latched_failure = false;
            if let (Some(host), Some(bounds)) = (self.video_host.as_mut(), self.video_host_bounds) {
                if let Err(error) = host.set_bounds(bounds, scale, false) {
                    warn!(%error, "failed to hide video host");
                }
            }
            return;
        }

        self.video_detach_latched_failure = false;
        if self.video_attach_latched_failure {
            // Player falls back to cover art; retry only after leaving Player.
            return;
        }
        if self.video_target_request.is_some() {
            // Keep a pending attach host geometry in sync without another RPC.
            if let (Some(host), Some(bounds)) = (self.video_host.as_mut(), self.video_host_bounds) {
                if let Err(error) = host.set_bounds(bounds, scale, true) {
                    warn!(%error, "failed to show pending video host");
                }
            }
            return;
        }

        let Some(bounds) = self.video_host_bounds else {
            return;
        };

        let Some(parent) = parent_hwnd_from_window(window) else {
            if !self.video_attach_latched_failure {
                warn!("could not read parent HWND for video host");
                self.state
                    .set_library_message("Video embed unavailable: no window handle.");
                self.video_attach_latched_failure = true;
                cx.notify();
            }
            return;
        };

        if self
            .video_host
            .as_ref()
            .is_some_and(|host| host.parent_u64() != parent)
        {
            if self.video_target_attached || self.video_attached_hwnd.is_some() {
                self.request_video_target(VideoTargetRequest::Detach, cx);
                if self.video_target_request.is_some() {
                    return;
                }
            }
            if !self.video_target_attached && self.video_attached_hwnd.is_none() {
                self.video_host = None;
            } else {
                return;
            }
        }

        if self.video_host.is_none() {
            match VideoHost::create(parent) {
                Ok(host) => {
                    self.video_host = Some(host);
                }
                Err(error) => {
                    if !self.video_attach_latched_failure {
                        warn!(%error, "failed to create video host");
                        self.state
                            .set_library_message(format!("Video host failed: {error}"));
                        self.video_attach_latched_failure = true;
                        cx.notify();
                    }
                    return;
                }
            }
        }

        let hwnd = {
            let Some(host) = self.video_host.as_mut() else {
                return;
            };
            match host.set_bounds(bounds, scale, true) {
                Ok(_) => host.hwnd_u64(),
                Err(error) => {
                    warn!(%error, "failed to show video host");
                    return;
                }
            }
        };

        if self.video_target_attached && self.video_attached_hwnd == Some(hwnd) {
            return;
        }
        self.request_video_target(VideoTargetRequest::Attach(hwnd), cx);
    }

    /// Synchronous detach used only from `Drop` (never from painting).
    fn detach_video_target(&mut self) -> bool {
        if !self.video_target_attached && self.video_attached_hwnd.is_none() {
            return true;
        }
        if let Err(error) = self
            .state
            .dispatch_playback(PlaybackCommand::SetVideoTarget(None))
        {
            warn!(%error, "clear video target failed");
            return false;
        }
        self.video_target_attached = false;
        self.video_attached_hwnd = None;
        true
    }

    fn begin_open_files(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from("Open media files")),
        });
        self._file_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok(Ok(Some(paths))) => {
                    this.dispatch(PlaybackCommand::OpenPaths(paths), cx);
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.state
                        .set_library_message(format!("File picker failed: {error}"));
                    cx.notify();
                }
                Err(_canceled) => {}
            });
        });
    }

    fn begin_choose_folder(&mut self, cx: &mut Context<Self>) {
        if this_is_scanning(&mut self.state) {
            self.state
                .set_library_message("A library scan is already running.");
            cx.notify();
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from("Choose a folder to scan")),
        });
        self._folder_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.dispatch(
                            PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(path)),
                            cx,
                        );
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.state
                        .set_library_message(format!("Folder picker failed: {error}"));
                    cx.notify();
                }
                Err(_canceled) => {}
            });
        });
    }
}

fn this_is_scanning(state: &mut AppState) -> bool {
    state.playback_snapshot().is_scanning
}

fn track_ratio(bounds: Bounds<Pixels>, position: Point<Pixels>) -> f32 {
    let width: f32 = bounds.size.width.into();
    if width <= f32::EPSILON {
        return 0.0;
    }
    let x: f32 = (position.x - bounds.origin.x).into();
    (x / width).clamp(0.0, 1.0)
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Drop for AppShell {
    fn drop(&mut self) {
        self.state.cancel_pending_load();
        // Detach libmpv from the child HWND before destroying it.
        let _ = self.detach_video_target();
        self.video_host = None;
    }
}

mod render;

#[cfg(test)]
mod tests {
    use super::track_ratio;
    use gpui::{bounds, point, px, size};

    #[test]
    fn should_compute_track_ratio_from_pointer() {
        let track = bounds(point(px(10.0), px(0.0)), size(px(100.0), px(10.0)));
        assert!((track_ratio(track, point(px(10.0), px(0.0))) - 0.0).abs() < 0.001);
        assert!((track_ratio(track, point(px(60.0), px(0.0))) - 0.5).abs() < 0.001);
        assert!((track_ratio(track, point(px(110.0), px(0.0))) - 1.0).abs() < 0.001);
        assert!((track_ratio(track, point(px(0.0), px(0.0))) - 0.0).abs() < 0.001);
    }
}
