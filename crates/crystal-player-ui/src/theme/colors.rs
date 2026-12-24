//! Color design tokens (dark theme defaults).

use gpui::{Hsla, Rgba, rgb};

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
pub const LIGHT_BG_PRIMARY: u32 = 0xF4F5F7;
/// Light theme secondary panel.
pub const LIGHT_BG_SECONDARY: u32 = 0xE8EAED;
/// Light theme tertiary surface.
pub const LIGHT_BG_TERTIARY: u32 = 0xDDDFE3;
/// Light theme card.
pub const LIGHT_BG_CARD: u32 = 0xFFFFFF;
/// Light theme primary text.
pub const LIGHT_TEXT_PRIMARY: u32 = 0x1A1D23;
/// Light theme secondary text.
pub const LIGHT_TEXT_SECONDARY: u32 = 0x5C6370;
/// Light theme muted text.
pub const LIGHT_TEXT_MUTED: u32 = 0x8A919C;
/// Light theme border.
pub const LIGHT_BORDER: u32 = 0xC5CAD3;

/// Converts a packed RGB token into GPUI [`Rgba`].
pub fn token_rgb(value: u32) -> Rgba {
    rgb(value)
}

/// Converts a packed RGB token into GPUI [`Hsla`].
pub fn token_hsla(value: u32) -> Hsla {
    rgb(value).into()
}
