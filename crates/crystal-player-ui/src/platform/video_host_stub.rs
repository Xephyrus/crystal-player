//! Non-Windows stub: video embedding is Windows-only for Phase 5.2.

use gpui::{Bounds, Pixels, Window};

/// Placeholder host so the shell compiles on non-Windows targets.
#[derive(Debug, Default)]
pub struct VideoHost;

/// Bottom overlay reservation (logical px); unused on stubs.
pub const OVERLAY_CUTOUT_LOGICAL: f32 = 100.0;

/// Stub for overlay cutout geometry on non-Windows platforms.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OverlayCutouts {
    pub bottom: f32,
    pub top: f32,
    pub top_x: f32,
    pub top_width: f32,
}

/// HWND bottom cutout height matching the immersive strip's revealed layout.
pub fn immersive_chrome_cutout_height(progress: f32) -> f32 {
    OVERLAY_CUTOUT_LOGICAL * progress.clamp(0.0, 1.0)
}

/// Slide offset for immersive transport content inside the fixed-height band.
pub fn immersive_chrome_strip_offset(progress: f32) -> f32 {
    OVERLAY_CUTOUT_LOGICAL * (1.0 - progress.clamp(0.0, 1.0))
}

impl VideoHost {
    /// Always fails outside Windows.
    pub fn create(_parent: u64) -> Result<Self, String> {
        Err("video embedding is only supported on Windows".into())
    }

    /// No-op.
    pub fn prepare_for_geometry_jump(&mut self) {}

    /// No-op; returns `false` (nothing changed).
    pub fn set_bounds(
        &mut self,
        _bounds: Bounds<Pixels>,
        _scale_factor: f32,
        _visible: bool,
        _overlays: OverlayCutouts,
    ) -> Result<bool, String> {
        Ok(false)
    }

    /// Always zero.
    pub fn hwnd_u64(&self) -> u64 {
        0
    }

    /// Always zero.
    pub fn parent_u64(&self) -> u64 {
        0
    }
}

/// Always returns `None` outside Windows.
pub fn parent_hwnd_from_window(_window: &Window) -> Option<u64> {
    None
}

/// Not handled outside Windows; callers should use GPUI's window zoom fallback.
pub fn toggle_maximize_window(_window: &Window) -> bool {
    false
}
