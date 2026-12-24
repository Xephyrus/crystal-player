//! Vendored Lucide-style SVG icons (ISC-inspired path set; embedded for GPUI `svg().data`).

mod data;

use crate::theme::{CONTROL_ICON_SIZE, Theme, size_px};
use gpui::{IntoElement, Rgba, prelude::*, svg};

pub use data::IconName;

/// Default control / nav icon size in logical pixels.
pub const ICON_SIZE: f32 = CONTROL_ICON_SIZE;

/// Renders a stroked Lucide icon tinted with `color` (SVG `currentColor`).
pub fn icon(name: IconName, color: Rgba, size: f32) -> impl IntoElement {
    svg()
        .data(name.svg_bytes())
        .size(size_px(size))
        .text_color(color)
        .flex_shrink_0()
}

/// Convenience: theme secondary text color at [`ICON_SIZE`].
pub fn icon_muted(name: IconName) -> impl IntoElement {
    let theme = Theme::current();
    icon(name, theme.text_secondary(), ICON_SIZE)
}
