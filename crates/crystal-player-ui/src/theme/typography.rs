//! Typography tokens.

use gpui::{Pixels, px};

/// Body text size.
pub const FONT_BODY: f32 = 14.0;
/// Secondary / caption text size.
pub const FONT_CAPTION: f32 = 12.0;
/// Section title size.
pub const FONT_TITLE: f32 = 20.0;
/// App brand title size (sidebar wordmark).
pub const FONT_BRAND: f32 = 18.0;

/// Converts a font-size token into GPUI pixels.
pub fn font_size(value: f32) -> Pixels {
    px(value)
}
