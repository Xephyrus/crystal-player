//! In-memory queue list for Player / Playlist pages.

use crate::components::common::{TextTooltip, ThumbSpec, empty_state, media_thumb};
use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::i18n;
use crate::theme::{
    CONTROL_HIT, FONT_BODY, FONT_CAPTION, HISTORY_ROW_H, RADIUS_MD, RADIUS_SM, SPACE_1, SPACE_2,
    SPACE_3, Theme, font_size, radius, size_px, space,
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

const QUEUE_ACTION_ICON: f32 = ICON_SIZE;
const QUEUE_THUMB_SIZE: f32 = 44.0;

/// Renders queue rows; `on_select` receives the queue index.
pub fn queue_list(
    entries: &[QueueEntryView],
    on_select: QueueIndexHandler,
    edit: QueueEditHandlers,
) -> impl IntoElement {
    let theme = Theme::current();

    if entries.is_empty() {
        // Compact: one localized sentence covers title + guidance.
        return empty_state(i18n::QUEUE_EMPTY(), "").into_any_element();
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

fn queue_row(
    entry: &QueueEntryView,
    current_index: Option<usize>,
    row_count: usize,
    theme: Theme,
    on_select: &QueueIndexHandler,
    edit: &QueueEditHandlers,
) -> AnyElement {
    let index = entry.index;
    let full_title = filename_tooltip(&entry.title);
    let title: SharedString = full_title.clone();
    let tip_body = format_queue_tooltip(&full_title);
    let row_group = SharedString::from(format!("queue-row-group-{index}"));
    let tip_left = space(SPACE_2) + size_px(QUEUE_THUMB_SIZE) + space(SPACE_3);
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
            size: QUEUE_THUMB_SIZE,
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
        .id(SharedString::from(format!("queue-row-wrap-{index}")))
        .w_full()
        .h(size_px(HISTORY_ROW_H))
        .pb(space(SPACE_2))
        .child(
            div()
                .id(SharedString::from(format!("queue-row-{index}")))
                .relative()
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
                        .aria_label(full_title.clone())
                        .group(row_group.clone())
                        .relative()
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
                                .aria_label(full_title.clone())
                                .flex_none()
                                .child(marker),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w(size_px(0.0))
                                .items_center()
                                .gap(space(SPACE_2))
                                .overflow_hidden()
                                .child(
                                    // HTML-style single-line ellipsis.
                                    div()
                                        .flex_1()
                                        .min_w(size_px(0.0))
                                        .text_size(font_size(FONT_BODY))
                                        .text_color(if is_current {
                                            theme.text_primary()
                                        } else {
                                            theme.text_secondary()
                                        })
                                        .truncate()
                                        .child(title),
                                )
                                .child(kind_chip(kind_badge, is_video || is_stream, theme)),
                        )
                        // Keep the tip inside the title/thumbnail hit area so it
                        // never covers the four row action buttons. It opens to
                        // the RIGHT of the thumbnail, inside the queue panel.
                        .child(
                            div()
                                .id(SharedString::from(format!("queue-title-tip-{index}")))
                                .absolute()
                                .left(tip_left)
                                .right(space(SPACE_1))
                                .top(size_px(0.0))
                                .max_h(size_px(56.0))
                                .overflow_hidden()
                                .invisible()
                                .group_hover(row_group, |style| style.visible())
                                .px(space(SPACE_1))
                                .py(space(SPACE_1))
                                .line_height(size_px(16.0))
                                .rounded(radius(RADIUS_SM))
                                .bg(theme.bg_card())
                                .border_1()
                                .border_color(theme.border())
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_primary())
                                .child(tip_body),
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
    title.replace(['\r', '\n'], " ").into()
}

/// Queue rows are narrow and the in-row tip must not grow beyond the title
/// column. Wrap at a conservative CJK-safe width and cap at three lines.
fn format_queue_tooltip(title: &SharedString) -> SharedString {
    const LINE_CHARS: usize = 11;
    const MAX_LINES: usize = 3;
    let flat = title.replace(['\r', '\n'], " ");
    let chars: Vec<char> = flat.chars().collect();
    let limit = LINE_CHARS * MAX_LINES;
    let truncated = chars.len() > limit;
    let take = if truncated { limit - 1 } else { chars.len() };
    let mut body = String::new();
    for (index, character) in chars.iter().take(take).enumerate() {
        if index > 0 && index % LINE_CHARS == 0 {
            body.push('\n');
        }
        body.push(*character);
    }
    if truncated {
        body.push('…');
    }
    body.into()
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
        .w(size_px(CONTROL_HIT))
        .h(size_px(CONTROL_HIT))
        .rounded(radius(RADIUS_MD))
        .border_1()
        .border_color(theme.bg_tertiary())
        .bg(theme.bg_tertiary())
        .opacity(if enabled { 1.0 } else { 0.3 })
        .tooltip(move |_, cx| TextTooltip::view(tooltip.clone(), cx))
        .when(enabled, |this| {
            this.focusable()
                .tab_stop(true)
                .focus_visible(|style| style.border_1().border_color(theme.accent()))
                .hover(|style| style.opacity(0.9))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_wrap_and_elide_long_queue_tooltip_titles() {
        let title: SharedString = format!("{}很长很长的视频文件名.mp4", "甲".repeat(40)).into();
        let body = format_queue_tooltip(&title).to_string();
        assert_eq!(body.lines().count(), 3);
        assert!(body.ends_with('…'));
        assert!(body.lines().all(|line| line.chars().count() <= 11));
        let short: SharedString = "clip.mp4".into();
        assert_eq!(format_queue_tooltip(&short), "clip.mp4");
    }
}
