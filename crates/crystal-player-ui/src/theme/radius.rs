//! Corner radius tokens.

use gpui::{Pixels, px};

/// Small controls.
pub const RADIUS_SM: f32 = 6.0;
/// Standard buttons.
pub const RADIUS_MD: f32 = 8.0;
/// Cards.
pub const RADIUS_LG: f32 = 12.0;
/// Dialogs.
pub const RADIUS_XL: f32 = 16.0;

/// Converts a radius token into GPUI pixels.
pub fn radius(value: f32) -> Pixels {
    px(value)
}
