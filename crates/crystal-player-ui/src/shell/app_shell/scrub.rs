//! Progress / volume scrub geometry and explicit drag state.
//!
//! Pure helpers stay free of GPUI `Context` so seek/volume settle rules can be
//! unit-tested without a window. `AppShell` owns [`ScrubState`] and dispatches
//! the resolved [`PlaybackCommand`] values.

use crate::theme::SPACE_3;
use gpui::{Bounds, Pixels, Point, px};
use std::time::{Duration, Instant};

/// Minimum horizontal/vertical motion that counts as a drag (not a click).
pub(super) const SCRUB_DRAG_SLOP_PX: f32 = 4.0;

/// Seek throttle while the pointer is held on the progress track.
pub(super) const SEEK_THROTTLE: Duration = Duration::from_millis(80);

/// Vertical / horizontal slack around a track for hit-testing remounts.
pub(super) const TRACK_HIT_PAD: Pixels = px(SPACE_3);

/// Which scrubber the pointer is driving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ScrubTarget {
    Progress,
    Volume,
}

/// Explicit pointer scrub state (replaces scattered `Option` fields).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum ScrubDrag {
    #[default]
    Idle,
    Dragging {
        target: ScrubTarget,
        origin: Point<Pixels>,
        last: Point<Pixels>,
    },
}

/// Outcome of ending a drag (mouse-up or lost capture).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScrubRelease {
    pub target: ScrubTarget,
    pub position: Point<Pixels>,
    /// True when the pointer moved past [`SCRUB_DRAG_SLOP_PX`] — settle once more.
    pub should_settle: bool,
}

/// Layout + pointer state for progress and volume scrubbers.
#[derive(Debug, Default)]
pub(super) struct ScrubState {
    progress_bounds: Option<Bounds<Pixels>>,
    volume_bounds: Option<Bounds<Pixels>>,
    drag: ScrubDrag,
    pending_progress_pointer: Option<Point<Pixels>>,
    pending_volume_pointer: Option<Point<Pixels>>,
    last_seek_at: Option<Instant>,
}

impl ScrubState {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn is_dragging(&self) -> bool {
        !matches!(self.drag, ScrubDrag::Idle)
    }

    pub(super) fn active_target(&self) -> Option<ScrubTarget> {
        match self.drag {
            ScrubDrag::Dragging { target, .. } => Some(target),
            ScrubDrag::Idle => None,
        }
    }

    pub(super) fn begin(&mut self, target: ScrubTarget, position: Point<Pixels>) {
        self.drag = ScrubDrag::Dragging {
            target,
            origin: position,
            last: position,
        };
    }

    pub(super) fn note_move(&mut self, position: Point<Pixels>) {
        if let ScrubDrag::Dragging { last, .. } = &mut self.drag {
            *last = position;
        }
    }

    /// Mouse-up inside the window: finish at the release point.
    pub(super) fn release_at(&mut self, position: Point<Pixels>) -> Option<ScrubRelease> {
        match std::mem::replace(&mut self.drag, ScrubDrag::Idle) {
            ScrubDrag::Dragging { target, origin, .. } => Some(ScrubRelease {
                target,
                position,
                should_settle: pointer_moved_for_scrub(origin, position),
            }),
            ScrubDrag::Idle => None,
        }
    }

    /// Button no longer held (left the window): finish at the last held point.
    pub(super) fn release_lost_capture(&mut self) -> Option<ScrubRelease> {
        match std::mem::replace(&mut self.drag, ScrubDrag::Idle) {
            ScrubDrag::Dragging {
                target,
                origin,
                last,
            } => Some(ScrubRelease {
                target,
                position: last,
                should_settle: pointer_moved_for_scrub(origin, last),
            }),
            ScrubDrag::Idle => None,
        }
    }

    /// Store fresh progress-track layout; return a pending click to replay.
    pub(super) fn apply_progress_bounds(
        &mut self,
        bounds: Bounds<Pixels>,
    ) -> Option<Point<Pixels>> {
        if !track_bounds_usable(bounds) {
            return None;
        }
        self.progress_bounds = Some(bounds);
        self.pending_progress_pointer
            .take()
            .filter(|position| pointer_near_track(bounds, *position))
    }

    /// Store fresh volume-track layout; return a pending click to replay.
    pub(super) fn apply_volume_bounds(&mut self, bounds: Bounds<Pixels>) -> Option<Point<Pixels>> {
        if !track_bounds_usable(bounds) {
            return None;
        }
        self.volume_bounds = Some(bounds);
        self.pending_volume_pointer
            .take()
            .filter(|position| pointer_near_track(bounds, *position))
    }

    /// Resolve a progress seek from a pointer sample.
    ///
    /// `dragging` uses mid-scrub hit rules (vertical drift allowed). Pass `true`
    /// when settling after release even though [`Self::drag`] is already Idle.
    pub(super) fn resolve_progress(
        &mut self,
        position: Point<Pixels>,
        duration: Option<Duration>,
        throttle: bool,
        now: Instant,
        dragging: bool,
    ) -> Option<Duration> {
        let Some(bounds) = usable_track_bounds(self.progress_bounds, position, dragging) else {
            if !dragging {
                self.progress_bounds = None;
                self.pending_progress_pointer = Some(position);
            }
            return None;
        };
        self.pending_progress_pointer = None;
        let duration = duration?;
        if throttle && should_throttle_seek(self.last_seek_at, now, SEEK_THROTTLE) {
            return None;
        }
        self.last_seek_at = Some(now);
        Some(seek_target(duration, track_ratio(bounds, position)))
    }

    /// Resolve a volume level from a pointer sample.
    pub(super) fn resolve_volume(
        &mut self,
        position: Point<Pixels>,
        dragging: bool,
    ) -> Option<f32> {
        let Some(bounds) = usable_track_bounds(self.volume_bounds, position, dragging) else {
            if !dragging {
                self.volume_bounds = None;
                self.pending_volume_pointer = Some(position);
            }
            return None;
        };
        self.pending_volume_pointer = None;
        Some(track_ratio(bounds, position))
    }
}

pub(super) fn track_ratio(bounds: Bounds<Pixels>, position: Point<Pixels>) -> f32 {
    let width: f32 = bounds.size.width.into();
    if width <= f32::EPSILON {
        return 0.0;
    }
    let x: f32 = (position.x - bounds.origin.x).into();
    (x / width).clamp(0.0, 1.0)
}

pub(super) fn track_bounds_usable(bounds: Bounds<Pixels>) -> bool {
    let width: f32 = bounds.size.width.into();
    width > f32::EPSILON
}

/// Accepts cached track bounds when non-empty.
///
/// While `dragging`, only width is checked so a vertical drift outside the
/// near-pad does not abort an in-progress scrub. Outside a drag, the pointer
/// must also be near the track (guards stale remount geometry).
pub(super) fn usable_track_bounds(
    bounds: Option<Bounds<Pixels>>,
    position: Point<Pixels>,
    dragging: bool,
) -> Option<Bounds<Pixels>> {
    let bounds = bounds?;
    if !track_bounds_usable(bounds) {
        return None;
    }
    if dragging || pointer_near_track(bounds, position) {
        Some(bounds)
    } else {
        None
    }
}

/// True when `position` lies on the track, with a little vertical slack for the
/// taller hit target. Used to ignore stale pending pointers after a remount.
pub(super) fn pointer_near_track(bounds: Bounds<Pixels>, position: Point<Pixels>) -> bool {
    let pad = TRACK_HIT_PAD;
    let left = bounds.origin.x - pad;
    let right = bounds.origin.x + bounds.size.width + pad;
    let top = bounds.origin.y - pad;
    let bottom = bounds.origin.y + bounds.size.height + pad;
    position.x >= left && position.x <= right && position.y >= top && position.y <= bottom
}

/// Horizontal/vertical scrub motion past the slop counts as a drag (not a click).
pub(super) fn pointer_moved_for_scrub(start: Point<Pixels>, end: Point<Pixels>) -> bool {
    let dx: f32 = (end.x - start.x).abs().into();
    let dy: f32 = (end.y - start.y).abs().into();
    dx > SCRUB_DRAG_SLOP_PX || dy > SCRUB_DRAG_SLOP_PX
}

pub(super) fn seek_target(duration: Duration, ratio: f32) -> Duration {
    Duration::from_secs_f64(duration.as_secs_f64() * f64::from(ratio.clamp(0.0, 1.0)))
}

pub(super) fn should_throttle_seek(
    last_seek_at: Option<Instant>,
    now: Instant,
    min_interval: Duration,
) -> bool {
    last_seek_at.is_some_and(|at| now.saturating_duration_since(at) < min_interval)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{bounds, point, size};

    fn track_at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        bounds(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn should_compute_track_ratio_from_pointer() {
        let track = track_at(10.0, 0.0, 100.0, 10.0);
        assert!((track_ratio(track, point(px(10.0), px(0.0))) - 0.0).abs() < 0.001);
        assert!((track_ratio(track, point(px(60.0), px(0.0))) - 0.5).abs() < 0.001);
        assert!((track_ratio(track, point(px(110.0), px(0.0))) - 1.0).abs() < 0.001);
        assert!((track_ratio(track, point(px(0.0), px(0.0))) - 0.0).abs() < 0.001);
    }

    #[test]
    fn should_reject_zero_width_track_bounds() {
        let empty = track_at(10.0, 0.0, 0.0, 10.0);
        assert!(!track_bounds_usable(empty));
        assert!(usable_track_bounds(Some(empty), point(px(10.0), px(0.0)), true).is_none());
    }

    #[test]
    fn should_reject_stale_pointer_far_from_remounted_track() {
        let track = track_at(400.0, 900.0, 88.0, 4.0);
        assert!(pointer_near_track(track, point(px(440.0), px(902.0))));
        // Fullscreen-era pointer near the right edge of a 1920px stage.
        assert!(!pointer_near_track(track, point(px(1726.0), px(1050.0))));
        assert!(usable_track_bounds(Some(track), point(px(1726.0), px(1050.0)), false).is_none());
    }

    #[test]
    fn should_keep_usable_bounds_while_dragging_with_vertical_drift() {
        let track = track_at(100.0, 200.0, 200.0, 4.0);
        let above = point(px(150.0), px(160.0));
        assert!(!pointer_near_track(track, above));
        assert_eq!(usable_track_bounds(Some(track), above, true), Some(track));
        assert!(usable_track_bounds(Some(track), above, false).is_none());
    }

    #[test]
    fn should_treat_small_pointer_jitter_as_click_not_scrub_drag() {
        let start = point(px(100.0), px(50.0));
        assert!(!pointer_moved_for_scrub(start, point(px(102.0), px(51.0))));
        assert!(pointer_moved_for_scrub(start, point(px(110.0), px(50.0))));
    }

    #[test]
    fn should_map_ratio_to_seek_target() {
        let duration = Duration::from_secs(100);
        assert_eq!(seek_target(duration, 0.0), Duration::ZERO);
        assert_eq!(seek_target(duration, 0.25), Duration::from_secs(25));
        assert_eq!(seek_target(duration, 1.0), Duration::from_secs(100));
        assert_eq!(seek_target(duration, 1.5), Duration::from_secs(100));
    }

    #[test]
    fn should_throttle_seek_within_interval() {
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_millis(40);
        let t2 = t0 + Duration::from_millis(80);
        assert!(should_throttle_seek(Some(t0), t1, SEEK_THROTTLE));
        assert!(!should_throttle_seek(Some(t0), t2, SEEK_THROTTLE));
        assert!(!should_throttle_seek(None, t1, SEEK_THROTTLE));
    }

    #[test]
    fn should_settle_only_after_real_drag_on_release() {
        let mut scrub = ScrubState::default();
        let start = point(px(100.0), px(50.0));
        scrub.begin(ScrubTarget::Progress, start);
        let click = scrub.release_at(point(px(102.0), px(51.0))).unwrap();
        assert!(!click.should_settle);
        assert!(!scrub.is_dragging());

        scrub.begin(ScrubTarget::Progress, start);
        scrub.note_move(point(px(140.0), px(50.0)));
        let drag = scrub.release_at(point(px(140.0), px(50.0))).unwrap();
        assert!(drag.should_settle);
        assert_eq!(drag.target, ScrubTarget::Progress);
        assert_eq!(drag.position, point(px(140.0), px(50.0)));
    }

    #[test]
    fn should_finish_lost_capture_at_last_held_position() {
        let mut scrub = ScrubState::default();
        scrub.begin(ScrubTarget::Volume, point(px(10.0), px(10.0)));
        scrub.note_move(point(px(40.0), px(12.0)));
        let release = scrub.release_lost_capture().unwrap();
        assert_eq!(release.target, ScrubTarget::Volume);
        assert_eq!(release.position, point(px(40.0), px(12.0)));
        assert!(release.should_settle);
        assert!(scrub.release_lost_capture().is_none());
    }

    #[test]
    fn should_queue_pending_pointer_until_bounds_arrive() {
        let mut scrub = ScrubState::default();
        let click = point(px(150.0), px(202.0));
        assert!(
            scrub
                .resolve_progress(
                    click,
                    Some(Duration::from_secs(10)),
                    false,
                    Instant::now(),
                    false
                )
                .is_none()
        );

        let track = track_at(100.0, 200.0, 200.0, 4.0);
        let replay = scrub.apply_progress_bounds(track);
        assert_eq!(replay, Some(click));
    }

    #[test]
    fn should_queue_pending_volume_until_bounds_arrive() {
        let mut scrub = ScrubState::default();
        let click = point(px(120.0), px(50.0));
        assert!(scrub.resolve_volume(click, false).is_none());

        let track = track_at(100.0, 48.0, 80.0, 4.0);
        assert_eq!(scrub.apply_volume_bounds(track), Some(click));
        // Far remount must not replay a stale pending click.
        assert!(
            scrub
                .resolve_volume(point(px(900.0), px(900.0)), false)
                .is_none()
        );
        let remount = track_at(400.0, 900.0, 88.0, 4.0);
        assert!(scrub.apply_volume_bounds(remount).is_none());
    }

    #[test]
    fn should_resolve_progress_and_volume_from_bounds() {
        let mut scrub = ScrubState::default();
        let track = track_at(0.0, 0.0, 100.0, 4.0);
        assert!(scrub.apply_progress_bounds(track).is_none());
        assert!(scrub.apply_volume_bounds(track).is_none());
        let now = Instant::now();
        let seek = scrub
            .resolve_progress(
                point(px(25.0), px(2.0)),
                Some(Duration::from_secs(40)),
                false,
                now,
                false,
            )
            .unwrap();
        assert_eq!(seek, Duration::from_secs(10));
        let volume = scrub
            .resolve_volume(point(px(75.0), px(2.0)), false)
            .unwrap();
        assert!((volume - 0.75).abs() < 0.001);
    }

    #[test]
    fn should_throttle_resolve_progress_through_scrub_state() {
        let mut scrub = ScrubState::default();
        let track = track_at(0.0, 0.0, 100.0, 4.0);
        assert!(scrub.apply_progress_bounds(track).is_none());
        let t0 = Instant::now();
        assert!(
            scrub
                .resolve_progress(
                    point(px(10.0), px(2.0)),
                    Some(Duration::from_secs(100)),
                    true,
                    t0,
                    true,
                )
                .is_some()
        );
        assert!(
            scrub
                .resolve_progress(
                    point(px(50.0), px(2.0)),
                    Some(Duration::from_secs(100)),
                    true,
                    t0 + Duration::from_millis(40),
                    true,
                )
                .is_none()
        );
        assert!(
            scrub
                .resolve_progress(
                    point(px(50.0), px(2.0)),
                    Some(Duration::from_secs(100)),
                    true,
                    t0 + Duration::from_millis(80),
                    true,
                )
                .is_some()
        );
    }

    #[test]
    fn should_expose_active_target_only_while_dragging() {
        let mut scrub = ScrubState::default();
        assert_eq!(scrub.active_target(), None);
        scrub.begin(ScrubTarget::Volume, point(px(1.0), px(1.0)));
        assert_eq!(scrub.active_target(), Some(ScrubTarget::Volume));
        assert!(scrub.is_dragging());
        let _ = scrub.release_at(point(px(1.0), px(1.0)));
        assert_eq!(scrub.active_target(), None);
    }

    #[test]
    fn should_clear_all_scrub_fields() {
        let mut scrub = ScrubState::default();
        let _ = scrub.apply_progress_bounds(track_at(0.0, 0.0, 10.0, 2.0));
        scrub.begin(ScrubTarget::Progress, point(px(1.0), px(1.0)));
        assert!(
            scrub
                .resolve_volume(point(px(2.0), px(2.0)), false)
                .is_none()
        );
        scrub.clear();
        assert!(!scrub.is_dragging());
        assert_eq!(scrub.active_target(), None);
        assert!(scrub.release_at(point(px(1.0), px(1.0))).is_none());
        // Cleared pending must not replay on the next usable layout.
        assert!(
            scrub
                .apply_volume_bounds(track_at(0.0, 0.0, 80.0, 2.0))
                .is_none()
        );
        assert!(
            scrub
                .apply_volume_bounds(track_at(0.0, 0.0, 0.0, 2.0))
                .is_none()
        );
    }
}
