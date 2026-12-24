//! Non-Windows stub: video embedding is Windows-only for Phase 5.2.

use gpui::{Bounds, Pixels, Window};

/// Placeholder host so the shell compiles on non-Windows targets.
#[derive(Debug, Default)]
pub struct VideoHost;

impl VideoHost {
    /// Always fails outside Windows.
    pub fn create(_parent: u64) -> Result<Self, String> {
        Err("video embedding is only supported on Windows".into())
    }

    /// No-op; returns `false` (nothing changed).
    pub fn set_bounds(
        &mut self,
        _bounds: Bounds<Pixels>,
        _scale_factor: f32,
        _visible: bool,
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
