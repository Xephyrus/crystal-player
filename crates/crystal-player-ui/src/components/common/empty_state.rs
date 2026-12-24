//! Empty-state placeholder used by unfinished pages.

use crate::theme::{FONT_BODY, FONT_TITLE, SPACE_2, SPACE_4, Theme, font_size, space};
use gpui::{IntoElement, SharedString, div, prelude::*};

/// Renders a centered empty-state message.
pub fn empty_state(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
) -> impl IntoElement {
    let theme = Theme::current();

    div()
        .flex()
        .flex_col()
        .gap(space(SPACE_2))
        .items_center()
        .justify_center()
        .size_full()
        .p(space(SPACE_4))
        .child(
            div()
                .text_size(font_size(FONT_TITLE))
                .text_color(theme.text_primary())
                .child(title.into()),
        )
        .child(
            div()
                .text_size(font_size(FONT_BODY))
                .text_color(theme.text_secondary())
                .child(description.into()),
        )
}
