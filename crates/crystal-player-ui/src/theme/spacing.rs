//! Spacing tokens based on a 4px grid.

use gpui::{Pixels, px};

/// 4px
pub const SPACE_1: f32 = 4.0;
/// 8px
pub const SPACE_2: f32 = 8.0;
/// 12px
pub const SPACE_3: f32 = 12.0;
/// 16px
pub const SPACE_4: f32 = 16.0;
/// 20px
pub const SPACE_5: f32 = 20.0;
/// 24px
pub const SPACE_6: f32 = 24.0;
/// 32px
pub const SPACE_8: f32 = 32.0;
/// 40px
pub const SPACE_10: f32 = 40.0;

/// Converts a spacing token into GPUI pixels.
pub fn space(value: f32) -> Pixels {
    px(value)
}
