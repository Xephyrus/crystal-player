//! Layout size tokens.

use gpui::{Pixels, px};

/// Sidebar width.
pub const SIDEBAR_WIDTH: f32 = 220.0;
/// Bottom playback bar height (thin tracks + single transport row).
pub const PLAYBACK_BAR_HEIGHT: f32 = 84.0;
/// Title bar / top strip height (transparent OS titlebar overlay).
pub const TITLE_BAR_HEIGHT: f32 = 40.0;
/// Default window width.
pub const WINDOW_WIDTH: f32 = 1280.0;
/// Default window height.
pub const WINDOW_HEIGHT: f32 = 800.0;

/// Lucide icon glyph size inside controls.
pub const CONTROL_ICON_SIZE: f32 = 18.0;
/// Square hit target for icon buttons (unified).
pub const CONTROL_HIT: f32 = 32.0;
/// Progress scrubber track height.
pub const TRACK_HEIGHT_PROGRESS: f32 = 3.0;
/// Volume scrubber track height.
pub const TRACK_HEIGHT_VOLUME: f32 = 3.0;

/// Converts a size token into GPUI pixels.
pub fn size_px(value: f32) -> Pixels {
    px(value)
}
