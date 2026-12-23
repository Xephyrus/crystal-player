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

/// Converts a packed RGB token into GPUI [`Rgba`].
pub fn token_rgb(value: u32) -> Rgba {
    rgb(value)
}

/// Converts a packed RGB token into GPUI [`Hsla`].
pub fn token_hsla(value: u32) -> Hsla {
    rgb(value).into()
}
