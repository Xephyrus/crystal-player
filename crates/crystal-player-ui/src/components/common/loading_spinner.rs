//! Animated loading indicator for media transitions.

use crate::components::icons::IconName;
use crate::i18n;
use crate::theme::{
    FONT_CAPTION, RADIUS_LG, SETTINGS_CHOICE_MIN_W, SPACE_3, Theme, font_size, radius, size_px,
    space,
};
use gpui::{IntoElement, TimedTransformation, Transformation, div, prelude::*, svg};
use std::time::Duration;

/// Retained-scene spin period — readable without depending on the UI pump.
const SPIN_PERIOD: Duration = Duration::from_millis(1100);

fn spinning_loader(theme: Theme, size: f32) -> impl IntoElement {
    // Animate the concrete [`svg`] element — opaque `icon()` wrappers do not
    // expose timed transforms. Retained-scene rotation keeps turning while a
    // load is pending even when the pump is quiet.
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(size_px(size))
        .h(size_px(size))
        .child(
            svg()
                .data(IconName::LoaderCircle.svg_bytes())
                .size(size_px(size))
                .text_color(theme.accent())
                .flex_shrink_0()
                .with_timed_transformation(TimedTransformation::rotation(
                    SPIN_PERIOD,
                    Transformation::default(),
                )),
        )
}

/// Compact spinning glyph for inline status rows (library scan, etc.).
pub fn loading_inline(theme: Theme, size: f32) -> impl IntoElement {
    spinning_loader(theme, size)
}

/// Centered spinner + localized caption (audio cover / empty stage).
///
/// Cancel stays on the transport bar / Esc — an X under the spinner reads as
/// “close dialog” and is intentionally omitted here.
pub fn loading_spinner(theme: Theme) -> impl IntoElement {
    div()
        .id("media-loading")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space(SPACE_3))
        .size_full()
        .child(spinning_loader(theme, 44.0))
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_secondary())
                .child(i18n::LOADING_MEDIA()),
        )
}

/// Absolute overlay on the video stage while a load / switch is pending.
pub fn loading_overlay(theme: Theme) -> impl IntoElement {
    div()
        .id("media-loading-overlay")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x0000_00B8))
        .occlude()
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(space(SPACE_3))
                .px(space(SPACE_3))
                .py(space(SPACE_3))
                .min_w(size_px(SETTINGS_CHOICE_MIN_W))
                .rounded(radius(RADIUS_LG))
                .bg(theme.bg_card())
                .border_1()
                .border_color(theme.border())
                .child(spinning_loader(theme, 36.0))
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_primary())
                        .child(i18n::LOADING_MEDIA()),
                ),
        )
}
