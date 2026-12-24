//! In-memory queue list for Player / Playlist pages.

use crate::components::common::{ThumbSpec, media_thumb};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, Theme, font_size, radius,
    size_px, space,
};
use crystal_player_application::QueueEntryView;
use gpui::{AnyElement, App, ClickEvent, IntoElement, SharedString, Window, div, prelude::*};

/// Renders queue rows; `on_select` receives the queue index.
pub fn queue_list(
    entries: &[QueueEntryView],
    on_select: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let theme = Theme::current();

    if entries.is_empty() {
        return div()
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_muted())
            .child(i18n::QUEUE_EMPTY())
            .into_any_element();
    }

    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let index = entry.index;
        let title: SharedString = entry.title.clone().into();
        let on_select = on_select.clone();
        let is_current = entry.is_current;
        let is_video = entry.is_video;
        let is_stream = entry.is_stream;
        let kind_badge: SharedString = if is_stream {
            i18n::BADGE_STREAM().into()
        } else if is_video {
            i18n::BADGE_VIDEO().into()
        } else {
            i18n::BADGE_AUDIO().into()
        };

        let index_label: SharedString = format!("{}", index + 1).into();
        let marker = media_thumb(
            ThumbSpec {
                thumbnail: entry.thumbnail.as_deref(),
                size: 44.0,
                is_video,
                is_stream,
                is_current,
                index_label: Some(index_label),
                border: if is_current {
                    theme.accent()
                } else {
                    theme.border()
                },
            },
            theme,
        );

        let row = div()
            .id(SharedString::from(format!("queue-{index}")))
            .flex()
            .items_center()
            .gap(space(SPACE_3))
            .px(space(SPACE_2))
            .py(space(SPACE_2))
            .rounded(radius(RADIUS_MD))
            .border_1()
            .border_color(if is_current {
                theme.accent()
            } else {
                theme.border()
            })
            .bg(if is_current {
                theme.bg_tertiary()
            } else {
                theme.bg_secondary()
            })
            .hover(|style| style.bg(theme.bg_tertiary()))
            .cursor_pointer()
            .on_click(move |event, window, cx| on_select(index, event, window, cx))
            .child(marker)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(size_px(0.0))
                    .gap(space(SPACE_1))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(space(SPACE_2))
                            .min_w(size_px(0.0))
                            .child(
                                div()
                                    .text_size(font_size(FONT_BODY))
                                    .text_color(if is_current {
                                        theme.text_primary()
                                    } else {
                                        theme.text_secondary()
                                    })
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(title),
                            )
                            .child(kind_chip(kind_badge, is_video || is_stream, theme)),
                    ),
            );
        rows.push(row.into_any_element());
    }

    div()
        .id("queue-list-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(size_px(0.0))
        .gap(space(SPACE_2))
        .overflow_y_scroll()
        .children(rows)
        .into_any_element()
}

fn kind_chip(label: SharedString, is_video: bool, theme: Theme) -> AnyElement {
    div()
        .flex_none()
        .px(space(SPACE_2))
        .py(space(SPACE_1))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .text_size(font_size(FONT_CAPTION))
        .text_color(if is_video {
            theme.accent()
        } else {
            theme.text_secondary()
        })
        .child(label)
        .into_any_element()
}
