//! Shared list-page chrome: heading row, hint, and body slot.

use crate::theme::{FONT_BRAND, FONT_CAPTION, SPACE_4, SPACE_6, Theme, font_size, space};
use gpui::{AnyElement, IntoElement, SharedString, div, prelude::*};

/// Padded list page with a heading (optional trailing control), hint, and body.
///
/// Used by Favorites / History (and similar catalog pages). Library keeps a
/// richer toolbar but still uses [`super::empty_state`] for empty bodies.
pub fn list_page_chrome(
    heading: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    body: AnyElement,
) -> impl IntoElement {
    let theme = Theme::current();

    div()
        .flex()
        .flex_col()
        .size_full()
        .p(space(SPACE_6))
        .gap(space(SPACE_4))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(space(SPACE_4))
                .child(
                    div()
                        .text_size(font_size(FONT_BRAND))
                        .text_color(theme.text_primary())
                        .child(heading.into()),
                )
                .children(trailing),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(hint.into()),
        )
        .child(body)
}
