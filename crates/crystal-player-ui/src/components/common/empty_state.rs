//! Centered empty-state used by list pages (Library / Favorites / History / queue).

use crate::theme::{FONT_BRAND, FONT_CAPTION, SPACE_2, SPACE_4, Theme, font_size, size_px, space};
use gpui::{IntoElement, SharedString, div, prelude::*};

/// Renders a centered empty-state message that fills remaining list-page space.
///
/// Typography matches list-page chrome (`FONT_BRAND` title, `FONT_CAPTION` body).
/// An empty `description` skips the secondary line (e.g. compact queue empty).
pub fn empty_state(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
) -> impl IntoElement {
    let theme = Theme::current();
    let description = description.into();
    let has_description = !description.is_empty();

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(size_px(0.0))
        .items_center()
        .justify_center()
        .gap(space(SPACE_2))
        .p(space(SPACE_4))
        .child(
            div()
                .text_size(font_size(FONT_BRAND))
                .text_color(theme.text_primary())
                .child(title.into()),
        )
        .when(has_description, |col| {
            col.child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(description),
            )
        })
}
