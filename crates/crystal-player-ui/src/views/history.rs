//! History page: recent playback progress with resume / delete actions.

use super::{ClickHandler, IdClickHandler};
use crate::components::common::{ThumbSpec, icon_button, media_thumb};
use crate::components::icons::IconName;
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{AnyElement, IntoElement, SharedString, div, prelude::*, uniform_list};

/// Actions wired by the shell into the History page.
#[derive(Clone)]
pub struct HistoryHandlers {
    pub on_play_history: IdClickHandler,
    pub on_delete_history: IdClickHandler,
    pub on_clear_history: ClickHandler,
    pub on_add_history_to_queue: IdClickHandler,
    pub on_play_next_history: IdClickHandler,
}

/// Renders recent playback history rows with resume and delete actions.
pub fn history_view(snapshot: &PlaybackSnapshot, handlers: HistoryHandlers) -> impl IntoElement {
    let theme = Theme::current();
    let count = snapshot.history.len();
    let heading: SharedString = format!("{} ({count})", i18n::PAGE_HISTORY()).into();
    let can_clear = count > 0;

    let entries: Vec<_> = snapshot.history.iter().cloned().collect();
    let row_handlers = handlers.clone();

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
                    .child(i18n::HISTORY_EMPTY_TITLE()),
            )
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(i18n::HISTORY_EMPTY_BODY()),
            )
            .into_any_element()
    } else {
        uniform_list("history-list", entries.len(), move |range, _window, _cx| {
            range
                .filter_map(|index| {
                    entries
                        .get(index)
                        .map(|entry| history_row(entry, &row_handlers, theme))
                })
                .collect::<Vec<AnyElement>>()
        })
        .flex_1()
        .min_h(size_px(0.0))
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
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(font_size(FONT_BRAND))
                        .text_color(theme.text_primary())
                        .child(heading),
                )
                .child({
                    let on_clear = handlers.on_clear_history.clone();
                    div()
                        .id("history-clear")
                        .px(space(SPACE_3))
                        .py(space(SPACE_2))
                        .rounded(radius(RADIUS_MD))
                        .bg(theme.bg_tertiary())
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_primary())
                        .opacity(if can_clear { 1.0 } else { 0.4 })
                        .when(can_clear, |this| {
                            this.hover(|style| style.opacity(0.9))
                                .cursor_pointer()
                                .on_click(move |event, window, cx| on_clear(event, window, cx))
                        })
                        .when(!can_clear, |this| this.cursor_default())
                        .child(i18n::BTN_CLEAR_HISTORY())
                }),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(i18n::HISTORY_HINT()),
        )
        .child(body)
}

fn history_row(
    entry: &crystal_player_application::HistoryEntryView,
    handlers: &HistoryHandlers,
    theme: Theme,
) -> AnyElement {
    let id = entry.id;
    let on_play = handlers.on_play_history.clone();
    let on_delete = handlers.on_delete_history.clone();
    let on_add_to_queue = handlers.on_add_history_to_queue.clone();
    let on_play_next = handlers.on_play_next_history.clone();
    let title: SharedString = entry.title.clone().into();
    let progress: SharedString = entry.progress_label.clone().into();
    let subtitle: SharedString = if entry.is_stream {
        i18n::HISTORY_RESUME_STREAM().into()
    } else {
        i18n::HISTORY_RESUME().into()
    };
    let is_video = entry.is_video;
    let is_stream = entry.is_stream;
    let thumb_el = media_thumb(
        ThumbSpec {
            thumbnail: entry.thumbnail.as_deref(),
            size: 44.0,
            is_video,
            is_stream,
            border: theme.border(),
            ..Default::default()
        },
        theme,
    );

    div()
        .id(SharedString::from(format!("history-{id}")))
        .w_full()
        .h(size_px(68.0))
        .pb(space(SPACE_2))
        .child(
            div()
                .flex()
                .w_full()
                .h_full()
                .items_center()
                .gap(space(SPACE_2))
                .pr(space(SPACE_2))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_secondary())
                .border_1()
                .border_color(theme.border())
                .child(
                    div()
                        .id(SharedString::from(format!("history-play-{id}")))
                        .aria_label(title.clone())
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|style| style.border_1().border_color(theme.accent()))
                        .flex()
                        .flex_1()
                        .h_full()
                        .items_center()
                        .gap(space(SPACE_3))
                        .min_w(size_px(0.0))
                        .pl(space(SPACE_3))
                        .pr(space(SPACE_2))
                        .overflow_hidden()
                        .rounded(radius(RADIUS_MD))
                        .border_1()
                        .border_color(gpui::rgba(0x0000_0000))
                        .hover(|style| style.bg(theme.bg_tertiary()))
                        .cursor_pointer()
                        .on_click(move |event, window, cx| on_play(id, event, window, cx))
                        .child(thumb_el)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap(space(SPACE_1))
                                .min_w(size_px(0.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(space(SPACE_2))
                                        .min_w(size_px(0.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(size_px(0.0))
                                                .text_size(font_size(FONT_BODY))
                                                .text_color(theme.text_primary())
                                                .whitespace_nowrap()
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .child(title),
                                        )
                                        .when(is_stream, |row| {
                                            row.child(kind_badge(i18n::BADGE_STREAM(), true, theme))
                                        })
                                        .when(is_video && !is_stream, |row| {
                                            row.child(kind_badge(i18n::BADGE_VIDEO(), true, theme))
                                        })
                                        .when(!is_video && !is_stream, |row| {
                                            row.child(kind_badge(i18n::BADGE_AUDIO(), false, theme))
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
                                .flex_none()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.accent())
                                .child(progress),
                        ),
                )
                .child(icon_button(
                    SharedString::from(format!("history-queue-{id}")),
                    IconName::ListPlus,
                    i18n::TIP_ADD_TO_QUEUE(),
                    theme.bg_tertiary(),
                    true,
                    move |event, window, cx| on_add_to_queue(id, event, window, cx),
                ))
                .child(icon_button(
                    SharedString::from(format!("history-play-next-{id}")),
                    IconName::SkipForward,
                    i18n::TIP_PLAY_NEXT(),
                    theme.bg_tertiary(),
                    true,
                    move |event, window, cx| on_play_next(id, event, window, cx),
                ))
                .child(icon_button(
                    SharedString::from(format!("history-delete-{id}")),
                    IconName::X,
                    i18n::TIP_DELETE_HISTORY(),
                    theme.bg_tertiary(),
                    true,
                    move |event, window, cx| on_delete(id, event, window, cx),
                )),
        )
        .into_any_element()
}

fn kind_badge(label: &'static str, emphasize: bool, theme: Theme) -> impl IntoElement {
    div()
        .flex_none()
        .px(space(SPACE_2))
        .py(space(SPACE_1))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .text_size(font_size(FONT_CAPTION))
        .text_color(if emphasize {
            theme.accent()
        } else {
            theme.text_secondary()
        })
        .child(label)
}
