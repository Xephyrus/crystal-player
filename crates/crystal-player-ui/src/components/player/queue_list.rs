//! In-memory queue list for Player / Playlist pages.

use crate::components::common::{TextTooltip, ThumbSpec, media_thumb};
use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, Theme, font_size, radius,
    size_px, space,
};
use crystal_player_application::QueueEntryView;
use gpui::{
    AnyElement, App, ClickEvent, IntoElement, SharedString, StatefulInteractiveElement, Window,
    div, prelude::*, uniform_list,
};
use std::rc::Rc;

/// Callback for a single queue row action.
pub type QueueIndexHandler = Rc<dyn Fn(usize, &ClickEvent, &mut Window, &mut App) + 'static>;
/// Callback for moving one queue row to another index.
pub type QueueMoveHandler = Rc<dyn Fn(usize, usize, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Row-level queue editing callbacks wired by the shell.
#[derive(Clone)]
pub struct QueueEditHandlers {
    /// Remove one row.
    pub on_remove: QueueIndexHandler,
    /// Move a row up/down.
    pub on_move: QueueMoveHandler,
    /// Promote a row to immediately after the current row.
    pub on_play_next: QueueIndexHandler,
}

const QUEUE_ACTION_HIT: f32 = 32.0;
const QUEUE_ACTION_ICON: f32 = ICON_SIZE;

/// Renders queue rows; `on_select` receives the queue index.
pub fn queue_list(
    entries: &[QueueEntryView],
    on_select: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    edit: QueueEditHandlers,
) -> impl IntoElement {
    let theme = Theme::current();

    if entries.is_empty() {
        return div()
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_muted())
            .child(i18n::QUEUE_EMPTY())
            .into_any_element();
    }

    let current_index = entries.iter().position(|entry| entry.is_current);
    let row_count = entries.len();
    let entries = entries.to_vec();
    uniform_list("queue-list", entries.len(), move |range, _window, _cx| {
        let on_select = on_select.clone();
        let edit = edit.clone();
        range
            .filter_map(|index| {
                entries.get(index).map(|entry| {
                    queue_row(entry, current_index, row_count, theme, &on_select, &edit)
                })
            })
            .collect::<Vec<AnyElement>>()
    })
    .flex_1()
    .min_h(size_px(0.0))
    .into_any_element()
}

fn queue_row<S>(
    entry: &QueueEntryView,
    current_index: Option<usize>,
    row_count: usize,
    theme: Theme,
    on_select: &S,
    edit: &QueueEditHandlers,
) -> AnyElement
where
    S: Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
{
    let index = entry.index;
    let title: SharedString = entry.title.clone().into();
    let title_tip = filename_tooltip(&entry.title);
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
    let play_next_enabled =
        current_index.is_some_and(|current| index != current && index != current + 1);
    let play_next = {
        let on_play_next = edit.on_play_next.clone();
        queue_action_button(
            SharedString::from(format!("queue-play-next-{index}")),
            IconName::ListPlus,
            i18n::TIP_PLAY_NEXT(),
            play_next_enabled,
            theme,
            move |event, window, cx| on_play_next(index, event, window, cx),
        )
    };
    let move_up = {
        let on_move = edit.on_move.clone();
        queue_action_button(
            SharedString::from(format!("queue-move-up-{index}")),
            IconName::ArrowUp,
            i18n::TIP_QUEUE_MOVE_UP(),
            index > 0,
            theme,
            move |event, window, cx| on_move(index, index - 1, event, window, cx),
        )
    };
    let move_down = {
        let on_move = edit.on_move.clone();
        queue_action_button(
            SharedString::from(format!("queue-move-down-{index}")),
            IconName::ArrowDown,
            i18n::TIP_QUEUE_MOVE_DOWN(),
            index + 1 < row_count,
            theme,
            move |event, window, cx| on_move(index, index + 1, event, window, cx),
        )
    };
    let remove = {
        let on_remove = edit.on_remove.clone();
        queue_action_button(
            SharedString::from(format!("queue-remove-{index}")),
            IconName::Trash2,
            i18n::TIP_QUEUE_REMOVE(),
            true,
            theme,
            move |event, window, cx| on_remove(index, event, window, cx),
        )
    };

    div()
        .id(SharedString::from(format!("queue-row-{index}")))
        .w_full()
        .h(size_px(68.0))
        .pb(space(SPACE_2))
        .child(
            div()
                .flex()
                .w_full()
                .h_full()
                .items_center()
                .gap(space(SPACE_1))
                .pr(space(SPACE_2))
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
                .child(
                    div()
                        .id(SharedString::from(format!("queue-{index}")))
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
                        .pl(space(SPACE_2))
                        .pr(space(SPACE_2))
                        .overflow_hidden()
                        .border_1()
                        .border_color(gpui::rgba(0x0000_0000))
                        .rounded(radius(RADIUS_MD))
                        .hover(|style| style.bg(theme.bg_tertiary()))
                        .cursor_pointer()
                        .on_click(move |event, window, cx| on_select(index, event, window, cx))
                        .child(
                            div()
                                .id(SharedString::from(format!("queue-thumb-{index}")))
                                .flex_none()
                                .tooltip(move |_, cx| TextTooltip::view(title_tip.clone(), cx))
                                .child(marker),
                        )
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
                                                .min_w(size_px(0.0))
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
                        ),
                )
                .child(play_next)
                .child(move_up)
                .child(move_down)
                .child(remove),
        )
        .into_any_element()
}

fn filename_tooltip(title: &str) -> SharedString {
    const MAX_CHARS: usize = 56;
    let single_line = title.replace(['\r', '\n'], " ");
    if single_line.chars().count() > MAX_CHARS {
        format!(
            "{}…",
            single_line.chars().take(MAX_CHARS).collect::<String>()
        )
        .into()
    } else {
        single_line.into()
    }
}

fn queue_action_button(
    id: SharedString,
    name: IconName,
    tooltip: impl Into<SharedString>,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let tooltip = tooltip.into();
    div()
        .id(id)
        .aria_label(tooltip.clone())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(size_px(QUEUE_ACTION_HIT))
        .h(size_px(QUEUE_ACTION_HIT))
        .rounded(radius(RADIUS_MD))
        .border_1()
        .border_color(theme.bg_tertiary())
        .opacity(if enabled { 1.0 } else { 0.3 })
        .tooltip(move |_, cx| TextTooltip::view(tooltip.clone(), cx))
        .when(enabled, |this| {
            this.focusable()
                .tab_stop(true)
                .focus_visible(|style| style.border_1().border_color(theme.accent()))
                .hover(|style| style.bg(theme.bg_tertiary()))
                .active(|style| style.opacity(0.75))
                .cursor_pointer()
                .on_click(on_click)
        })
        .when(!enabled, |this| this.cursor_default())
        .child(icon(
            name,
            if enabled {
                theme.text_secondary()
            } else {
                theme.text_muted()
            },
            QUEUE_ACTION_ICON,
        ))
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
