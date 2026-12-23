//! Layout size tokens.

use gpui::{Pixels, px};

/// Sidebar width.
pub const SIDEBAR_WIDTH: f32 = 220.0;
/// Bottom playback bar height (Phase 3.1 control strip with progress + volume).
pub const PLAYBACK_BAR_HEIGHT: f32 = 120.0;
/// Title bar / top strip height.
pub const TITLE_BAR_HEIGHT: f32 = 40.0;
/// Default window width.
pub const WINDOW_WIDTH: f32 = 1280.0;
/// Default window height.
pub const WINDOW_HEIGHT: f32 = 800.0;

/// Converts a size token into GPUI pixels.
pub fn size_px(value: f32) -> Pixels {
    px(value)
}
