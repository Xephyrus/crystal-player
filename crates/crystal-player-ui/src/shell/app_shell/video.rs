//! Video host orchestration for AppShell (async attach/detach, bounds, fallback).

use super::*;
use crate::platform::{OVERLAY_CUTOUT_LOGICAL, OverlayCutouts, immersive_chrome_cutout_height};

const IMMERSIVE_CHROME_TICK_MS: u64 = 16;
const IMMERSIVE_CHROME_ENTER_STIFFNESS: f32 = 320.0;
const IMMERSIVE_CHROME_ENTER_DAMPING: f32 = 32.0;
const IMMERSIVE_CHROME_EXIT_STIFFNESS: f32 = 380.0;
const IMMERSIVE_CHROME_EXIT_DAMPING: f32 = 36.0;
const IMMERSIVE_CHROME_SUBSTEPS: u32 = 4;

impl AppShell {
    /// Whether any part of the immersive bar animation is still on-screen.
    pub(super) fn immersive_chrome_active(&self) -> bool {
        self.immersive_chrome_target
            || self.immersive_chrome_progress > 0.0001
            || self.immersive_chrome_velocity.abs() > 0.001
    }

    /// Starts a spring toward the current target. Value and velocity are kept
    /// when hover flips mid-flight, so the bar is naturally interruptible.
    fn start_immersive_chrome_tween(&mut self, cx: &mut Context<Self>) {
        self.immersive_chrome_generation = self.immersive_chrome_generation.wrapping_add(1);
        let generation = self.immersive_chrome_generation;
        self._immersive_chrome_task = cx.spawn(async move |this, cx| {
            let mut last = std::time::Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(IMMERSIVE_CHROME_TICK_MS))
                    .await;
                let now = std::time::Instant::now();
                let dt = now
                    .duration_since(last)
                    .as_secs_f32()
                    .clamp(0.0, 1.0 / 30.0);
                last = now;
                let keep_going = this
                    .update(cx, |this, cx| {
                        if this.immersive_chrome_generation != generation {
                            return false;
                        }
                        let target = if this.immersive_chrome_target {
                            1.0
                        } else {
                            0.0
                        };
                        let (stiffness, damping) = if target > 0.5 {
                            (
                                IMMERSIVE_CHROME_ENTER_STIFFNESS,
                                IMMERSIVE_CHROME_ENTER_DAMPING,
                            )
                        } else {
                            (
                                IMMERSIVE_CHROME_EXIT_STIFFNESS,
                                IMMERSIVE_CHROME_EXIT_DAMPING,
                            )
                        };
                        let mut value = this.immersive_chrome_progress;
                        let mut velocity = this.immersive_chrome_velocity;
                        let sub_dt = dt / IMMERSIVE_CHROME_SUBSTEPS as f32;
                        for _ in 0..IMMERSIVE_CHROME_SUBSTEPS {
                            let accel = -stiffness * (value - target) - damping * velocity;
                            velocity += accel * sub_dt;
                            value += velocity * sub_dt;
                        }
                        let settled = (value - target).abs() < 0.001 && velocity.abs() < 0.001;
                        if settled {
                            value = target;
                            velocity = 0.0;
                        }
                        this.immersive_chrome_progress = value;
                        this.immersive_chrome_velocity = velocity;
                        cx.notify();
                        !settled
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        });
        cx.notify();
    }

    /// Records Player video-host layout bounds; notifies only when they change.
    pub(super) fn apply_video_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if self.video_host_bounds == Some(bounds) {
            return;
        }
        self.video_host_bounds = Some(bounds);
        cx.notify();
    }

    /// Reveals / hides immersive transport chrome from the pointer position.
    ///
    /// The hot-zone is the bottom [`OVERLAY_CUTOUT_LOGICAL`] of the Player stage
    /// (audio cover or video surface). Prefer the stage canvas rect; when it is
    /// not yet reported (common right after a fullscreen jump on audio), fall
    /// back to `window_bounds` so music fullscreen still reveals the strip.
    /// For video, revealed chrome also punches a matching HWND strip via
    /// [`Self::sync_video_host`].
    pub(super) fn update_immersive_chrome_hotzone(
        &mut self,
        position: Point<Pixels>,
        is_fullscreen: bool,
        window_bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if !is_fullscreen {
            if self.immersive_chrome_active() {
                self.immersive_chrome_target = false;
                self.immersive_chrome_progress = 0.0;
                self.immersive_chrome_velocity = 0.0;
                self.immersive_chrome_generation = self.immersive_chrome_generation.wrapping_add(1);
                self._immersive_chrome_task = Task::ready(());
                cx.notify();
            }
            return;
        }
        // Immersive strip only exists on the Player page (audio or video).
        if self.state.current_section() != NavigationSection::Player {
            if self.immersive_chrome_active() {
                self.immersive_chrome_target = false;
                self.immersive_chrome_progress = 0.0;
                self.immersive_chrome_velocity = 0.0;
                self.immersive_chrome_generation = self.immersive_chrome_generation.wrapping_add(1);
                self._immersive_chrome_task = Task::ready(());
                cx.notify();
            }
            return;
        }
        // Keep the strip revealed for the whole scrub so unmounting mid-drag
        // cannot leave stale volume/progress bounds behind.
        if self.scrub.is_dragging() {
            if !self.immersive_chrome_target {
                self.immersive_chrome_target = true;
                self.start_immersive_chrome_tween(cx);
            }
            return;
        }
        let stage = self.video_host_bounds.unwrap_or(window_bounds);
        let left = f32::from(stage.origin.x);
        let top = f32::from(stage.origin.y);
        let right = left + f32::from(stage.size.width);
        let bottom = top + f32::from(stage.size.height);
        let zone_top = (bottom - OVERLAY_CUTOUT_LOGICAL).max(top);
        let x = f32::from(position.x);
        let y = f32::from(position.y);
        let inside = x >= left && x <= right && y >= zone_top && y <= bottom;
        if inside != self.immersive_chrome_target {
            self.immersive_chrome_target = inside;
            self.start_immersive_chrome_tween(cx);
        }
    }

    /// Clears scrub state and restores shell focus when immersive chrome finishes hiding.
    pub(super) fn sync_immersive_chrome_lifecycle(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.immersive_chrome_active();
        if self.last_immersive_chrome_active && !active {
            self.clear_track_scrub_state();
            cx.focus_self(window);
            cx.notify();
        }
        self.last_immersive_chrome_active = active;
    }

    /// Hides the embed plate and drops cached bounds when the window chrome
    /// jumps (fullscreen / maximize). Several frames stay hidden so the next
    /// show uses the settled stage rect instead of morphing from the top-left.
    pub(super) fn note_window_geometry(&mut self, window: &Window, cx: &mut Context<Self>) {
        let fullscreen = window.is_fullscreen();
        self.track_window_for_persistence(window);
        let size = window.bounds().size;
        let size_key = (f32::from(size.width), f32::from(size.height));
        let fullscreen_changed = self.last_window_fullscreen != Some(fullscreen);
        let size_changed = self
            .last_window_size
            .is_some_and(|(w, h)| (w - size_key.0).abs() > 2.0 || (h - size_key.1).abs() > 2.0);
        self.last_window_fullscreen = Some(fullscreen);
        if !fullscreen {
            self.immersive_chrome_target = false;
            self.immersive_chrome_progress = 0.0;
            self.immersive_chrome_velocity = 0.0;
            self.immersive_chrome_generation = self.immersive_chrome_generation.wrapping_add(1);
            self._immersive_chrome_task = Task::ready(());
        }
        if self.last_window_size.is_none() {
            self.last_window_size = Some(size_key);
            return;
        }
        if !fullscreen_changed && !size_changed {
            return;
        }
        self.last_window_size = Some(size_key);
        // Drop stale geometry and keep the plate hidden while layout reflows.
        // Four frames covers maximize/fullscreen intermediate sizes before
        // MoveWindow sees the settled stage rect (avoids top-left morph).
        self.video_host_bounds = None;
        self.video_geometry_settle = 4;
        self.immersive_chrome_target = false;
        self.immersive_chrome_progress = 0.0;
        self.immersive_chrome_velocity = 0.0;
        self.immersive_chrome_generation = self.immersive_chrome_generation.wrapping_add(1);
        self._immersive_chrome_task = Task::ready(());
        // Progress / volume tracks remount at new window coords. Drop scrub
        // state so a leftover fullscreen pointer cannot map onto the windowed
        // track and jump volume to 100% (or seek to the end).
        self.clear_track_scrub_state();
        if let Some(host) = self.video_host.as_mut() {
            host.prepare_for_geometry_jump();
        }
        cx.notify();
    }

    /// Consumes one completed async video-target update and updates shell state.
    pub(super) fn handle_video_target_result(&mut self, cx: &mut Context<Self>) {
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
                self.state.set_status_error(
                    crystal_player_application::status_messages::video_embed_failed(
                        crate::i18n::locale(),
                        error,
                    ),
                );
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
    pub(super) fn request_video_target(
        &mut self,
        request: VideoTargetRequest,
        cx: &mut Context<Self>,
    ) {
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
                    self.state.set_status_error(
                        crystal_player_application::status_messages::video_embed_failed(
                            crate::i18n::locale(),
                            error,
                        ),
                    );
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
    pub(super) fn sync_video_host(
        &mut self,
        window: &Window,
        has_video: bool,
        load_pending: bool,
        cx: &mut Context<Self>,
    ) {
        let on_player = self.state.current_section() == NavigationSection::Player;
        let scale = window.scale_factor();
        // While a load / fullscreen geometry transition is settling, keep the
        // HWND hidden so the GPUI spinner overlay is not covered by libmpv
        // paint (HWND_TOP). Immersive chrome (when revealed) punches a bottom
        // strip so the overlaid transport bar can paint above the plate.
        let settling = self.video_geometry_settle > 0;
        let show_host = !load_pending && !settling;
        // Cutout height must match the strip's layout height (`progress * H`),
        // not content opacity — otherwise mid-tween controls sit under HWND.
        let chrome_cutout = if window.is_fullscreen() {
            immersive_chrome_cutout_height(self.immersive_chrome_progress)
        } else {
            0.0
        };
        // Fullscreen toasts sit top-right above the GPUI layer. Punch only the
        // toast stack's measured rectangle (never a full-width black band).
        let (cutout_top, cutout_top_x, cutout_top_width) = if window.is_fullscreen() {
            if !self.toasts.is_empty() {
                match (self.toast_bounds, self.video_host_bounds) {
                    (Some(toast), Some(host)) => {
                        let height =
                            (f32::from(toast.bottom()) - f32::from(host.origin.y)).max(0.0);
                        let x = (f32::from(toast.origin.x) - f32::from(host.origin.x)).max(0.0);
                        (height, x, f32::from(toast.size.width).max(0.0))
                    }
                    _ => (0.0, 0.0, 0.0),
                }
            } else {
                (0.0, 0.0, 0.0)
            }
        } else {
            (0.0, 0.0, 0.0)
        };
        let overlays = OverlayCutouts {
            bottom: chrome_cutout,
            top: cutout_top,
            top_x: cutout_top_x,
            top_width: cutout_top_width,
        };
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
                if let Err(error) = host.set_bounds(bounds, scale, false, OverlayCutouts::default())
                {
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
                if let Err(error) = host.set_bounds(bounds, scale, false, OverlayCutouts::default())
                {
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
                if let Err(error) = host.set_bounds(bounds, scale, show_host, overlays) {
                    warn!(%error, "failed to show pending video host");
                }
            }
            return;
        }

        let Some(bounds) = self.video_host_bounds else {
            return;
        };

        // After fullscreen/maximize, wait a few frames so intermediate layout
        // sizes never reach MoveWindow (avoids a top-left → center morph).
        if self.video_geometry_settle > 0 {
            self.video_geometry_settle = self.video_geometry_settle.saturating_sub(1);
            if let Some(host) = self.video_host.as_mut() {
                let _ = host.set_bounds(bounds, scale, false, OverlayCutouts::default());
            }
            cx.notify();
            return;
        }

        let Some(parent) = parent_hwnd_from_window(window) else {
            if !self.video_attach_latched_failure {
                warn!("could not read parent HWND for video host");
                self.state.set_status_error(
                    crystal_player_application::status_messages::video_embed_unavailable(
                        crate::i18n::locale(),
                    ),
                );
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
                        self.state.set_status_error(
                            crystal_player_application::status_messages::video_host_failed(
                                crate::i18n::locale(),
                                error,
                            ),
                        );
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
            match host.set_bounds(bounds, scale, show_host, overlays) {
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
    pub(super) fn detach_video_target(&mut self) -> bool {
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
}
