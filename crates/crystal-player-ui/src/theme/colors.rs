//! Color design tokens (dark theme defaults).

use gpui::{Hsla, Rgba, rgb, rgba};

/// Primary window background.
pub const BG_PRIMARY: u32 = 0x111318;
/// Secondary panel background.
pub const BG_SECONDARY: u32 = 0x191D24;
/// Tertiary / elevated surface.
pub const BG_TERTIARY: u32 = 0x222833;
/// Card surface.
pub const BG_CARD: u32 = 0x1C2129;
/// Primary text.
pub const TEXT_PRIMARY: u32 = 0xF4F5F7;
/// Secondary text.
pub const TEXT_SECONDARY: u32 = 0xA1A8B3;
/// Muted text.
pub const TEXT_MUTED: u32 = 0x6F7784;
/// Brand accent.
pub const ACCENT: u32 = 0x4F8CFF;
/// Border color.
pub const BORDER: u32 = 0x303743;
/// Success color.
pub const SUCCESS: u32 = 0x35B779;
/// Error color.
pub const ERROR: u32 = 0xF05D62;
/// Windows caption close red (default / idle).
pub const WINDOW_CLOSE: u32 = 0xE81123;
/// Slightly darker close red on hover.
pub const WINDOW_CLOSE_HOVER: u32 = 0xC50F1F;

/// Light theme primary background.
pub const LIGHT_BG_PRIMARY: u32 = 0xF3F5F9;
/// Light theme secondary panel.
pub const LIGHT_BG_SECONDARY: u32 = 0xE7ECF3;
/// Light theme tertiary surface.
pub const LIGHT_BG_TERTIARY: u32 = 0xD8DFE9;
/// Light theme card.
pub const LIGHT_BG_CARD: u32 = 0xFFFFFF;
/// Light theme primary text.
pub const LIGHT_TEXT_PRIMARY: u32 = 0x17212C;
/// Light theme secondary text.
pub const LIGHT_TEXT_SECONDARY: u32 = 0x3F4B5B;
/// Light theme muted text.
pub const LIGHT_TEXT_MUTED: u32 = 0x5A6676;
/// Light theme border.
pub const LIGHT_BORDER: u32 = 0xBCC6D4;
/// Light theme accent (darker blue so selected chips with white text meet
/// normal-text contrast; the dark accent remains the design default).
pub const LIGHT_ACCENT: u32 = 0x2E6BD6;

/// Opaque black letterbox behind video surfaces (theme-independent).
pub const VIDEO_LETTERBOX: u32 = 0x000000;
/// Fully transparent fill / border (`RRGGBBAA`).
pub const TRANSPARENT_RGBA: u32 = 0x0000_0000;
/// Near-invisible black so GPUI still hit-tests a stage over HWND video.
pub const HIT_TEST_FILL_RGBA: u32 = 0x0000_0008;

/// Converts a packed RGB token into GPUI [`Rgba`].
pub fn token_rgb(value: u32) -> Rgba {
    rgb(value)
}

/// Converts a packed `RRGGBBAA` token into GPUI [`Rgba`].
pub fn token_rgba(value: u32) -> Rgba {
    rgba(value)
}

/// Converts a packed RGB token into GPUI [`Hsla`].
pub fn token_hsla(value: u32) -> Hsla {
    rgb(value).into()
}
