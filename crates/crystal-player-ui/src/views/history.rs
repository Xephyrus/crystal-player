//! History page: recent playback progress with click-to-resume rows.

use super::IdClickHandler;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{IntoElement, SharedString, div, prelude::*};

/// Renders recent playback history rows; clicking a row resumes it.
pub fn history_view(
    snapshot: &PlaybackSnapshot,
    on_play_history: IdClickHandler,
) -> impl IntoElement {
    let theme = Theme;
    let count = snapshot.history.len();
    let heading: SharedString = format!("History ({count})").into();

    let mut rows = Vec::with_capacity(count);
    for entry in snapshot.history.iter() {
        let id = entry.id;
        let on_play = on_play_history.clone();
        let title: SharedString = entry.title.clone().into();
        let progress: SharedString = entry.progress_label.clone().into();
        let subtitle: SharedString = if entry.is_stream {
            "Stream · click to resume".into()
        } else {
            "Click to resume".into()
        };
        rows.push(
            div()
                .id(SharedString::from(format!("history-{id}")))
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px(space(SPACE_3))
                .py(space(SPACE_2))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_card())
                .hover(|style| style.opacity(0.92))
                .cursor_pointer()
                .on_click(move |event, window, cx| on_play(id, event, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space(SPACE_1))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space(SPACE_2))
                                .child(
                                    div()
                                        .text_size(font_size(FONT_BODY))
                                        .text_color(theme.text_primary())
                                        .child(title),
                                )
                                .when(entry.is_stream, |row| {
                                    row.child(
                                        div()
                                            .text_size(font_size(FONT_CAPTION))
                                            .text_color(theme.accent())
                                            .child("Stream"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(subtitle),
                        ),
                )
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.accent())
                        .child(progress),
                )
                .into_any_element(),
        );
    }

    let body = if count == 0 {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(space(SPACE_2))
            .child(
                div()
                    .text_size(font_size(FONT_BRAND))
                    .text_color(theme.text_primary())
                    .child("No playback history yet"),
            )
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(
                        "Paused or stopped local tracks and http(s) streams appear here for resume.",
                    ),
            )
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .gap(space(SPACE_1))
            .children(rows)
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .p(space(SPACE_6))
        .gap(space(SPACE_4))
        .child(
            div()
                .text_size(font_size(FONT_BRAND))
                .text_color(theme.text_primary())
                .child(heading),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child("Local tracks with saved progress; click a row to continue playback."),
        )
        .child(body)
}
