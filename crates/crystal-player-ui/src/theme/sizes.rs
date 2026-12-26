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
/// Library scan progress track height.
pub const TRACK_HEIGHT_SCAN: f32 = 4.0;
/// Larger hit area around a thin scrub track (visual track stays TRACK_HEIGHT_*).
pub const TRACK_HIT_H: f32 = 14.0;
/// Volume scrubber track width.
pub const VOLUME_TRACK_W: f32 = 88.0;

/// Player video stage minimum width.
pub const STAGE_MIN_W: f32 = 240.0;
/// Player video stage minimum height (windowed column).
pub const STAGE_MIN_H: f32 = 200.0;
/// Embedded video host minimum height.
pub const VIDEO_HOST_MIN_H: f32 = 180.0;
/// Windowed player title row (brand title + optional badges).
pub const PLAYER_TITLE_ROW_H: f32 = 28.0;
/// Windowed track / subtitle chip row under the stage transport.
/// Fixed so audio↔video track changes do not reflow the flex stage height.
pub const TRACK_CONTROLS_H: f32 = 36.0;
/// Player side queue panel max width.
pub const QUEUE_PANEL_MAX_W: f32 = 360.0;
/// Floating text tooltip max width (long titles wrap inside this box).
pub const TOOLTIP_MAX_W: f32 = 280.0;
/// Idle brand logo cover size on the stage.
pub const COVER_IDLE: f32 = 200.0;
/// Artwork cover size on the stage.
pub const COVER_ART: f32 = 320.0;

/// Library list row height (including bottom padding gap).
pub const LIBRARY_ROW_H: f32 = 80.0;
/// History list row height (including bottom padding gap).
pub const HISTORY_ROW_H: f32 = 68.0;
/// Library search field height.
pub const SEARCH_FIELD_H: f32 = 36.0;
/// Library search clear control hit target.
pub const SEARCH_CLEAR_HIT: f32 = 24.0;
/// Search canvas typed-text row height.
pub const SEARCH_TEXT_H: f32 = 20.0;
/// Search canvas / field line height (taller than the 12px caption glyph size).
pub const SEARCH_LINE_H: f32 = 18.0;
/// Library scan progress bar width.
pub const SCAN_PROGRESS_W: f32 = 160.0;
/// Small inline icon (clear / dense chrome).
pub const ICON_SM: f32 = 14.0;
/// Medium inline icon (search field).
pub const ICON_MD: f32 = 16.0;
/// Sidebar brand logo square size.
pub const BRAND_LOGO: f32 = 36.0;

/// Playback clock (position / duration) label minimum width.
pub const CLOCK_LABEL_MIN_W: f32 = 52.0;
/// Volume percentage label minimum width.
pub const VOLUME_PCT_MIN_W: f32 = 36.0;
/// Bottom-bar now-playing title column minimum width.
pub const TITLE_BLOCK_MIN_W: f32 = 160.0;
/// Bottom-bar now-playing title column maximum width.
pub const TITLE_BLOCK_MAX_W: f32 = 240.0;
/// Toast stack offset below the title bar.
pub const TOAST_TOP: f32 = 52.0;

/// Settings choice chip minimum width.
pub const SETTINGS_CHOICE_MIN_W: f32 = 120.0;
/// Settings appearance icon hit target.
pub const SETTINGS_APPEARANCE_HIT: f32 = 44.0;

/// Converts a size token into GPUI pixels.
pub fn size_px(value: f32) -> Pixels {
    px(value)
}
