//! Simple in-memory queue list for Player / Playlist pages.

use crate::theme::{
    FONT_BODY, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, Theme, font_size, radius, space,
};
use crystal_player_application::QueueEntryView;
use gpui::{App, ClickEvent, IntoElement, SharedString, Window, div, prelude::*};

/// Renders queue rows; `on_select` receives the queue index.
pub fn queue_list(
    entries: &[QueueEntryView],
    on_select: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let theme = Theme;

    if entries.is_empty() {
        return div()
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_muted())
            .child("Queue is empty. Use Load Demo to add tracks.")
            .into_any_element();
    }

    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let index = entry.index;
        let title: SharedString = entry.title.clone().into();
        let marker: SharedString = if entry.is_current {
            "▶".into()
        } else {
            format!("{}.", index + 1).into()
        };
        let on_select = on_select.clone();
        let row = div()
            .id(SharedString::from(format!("queue-{index}")))
            .flex()
            .items_center()
            .gap(space(SPACE_2))
            .px(space(SPACE_3))
            .py(space(SPACE_2))
            .rounded(radius(RADIUS_MD))
            .bg(if entry.is_current {
                theme.bg_tertiary()
            } else {
                theme.bg_card()
            })
            .hover(|style| style.opacity(0.92))
            .cursor_pointer()
            .on_click(move |event, window, cx| on_select(index, event, window, cx))
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.accent())
                    .min_w(space(SPACE_3))
                    .child(marker),
            )
            .child(
                div()
                    .text_size(font_size(FONT_BODY))
                    .text_color(theme.text_primary())
                    .child(title),
            );
        rows.push(row.into_any_element());
    }

    div()
        .flex()
        .flex_col()
        .gap(space(SPACE_1))
        .children(rows)
        .into_any_element()
}
