//! Playlist page: in-memory playback queue (Phase 3.2 / 5.1 session restore).

use crate::components::player::{QueueEditHandlers, queue_list};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6,
    Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use crystal_player_application::QueueLane;
use gpui::{App, ClickEvent, IntoElement, SharedString, Window, div, prelude::*};

use super::{ClickHandler, ContentHandlers};

/// Renders the Playlist section backed by the in-memory playback queue.
pub fn playlist_view<Select, Clear, Fullscreen>(
    snapshot: &PlaybackSnapshot,
    handlers: ContentHandlers<Select, Clear, Fullscreen>,
) -> impl IntoElement
where
    Select: Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    Clear: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Fullscreen: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let theme = Theme::current();
    let queue_count = snapshot.queue.len();
    let heading: SharedString = format!("{} ({queue_count})", i18n::PLAYLIST_HEADING()).into();
    let audio_tab_label: SharedString = format!(
        "{} ({})",
        i18n::QUEUE_LANE_AUDIO(),
        snapshot.audio_queue_len
    )
    .into();
    let video_tab_label: SharedString = format!(
        "{} ({})",
        i18n::QUEUE_LANE_VIDEO(),
        snapshot.video_queue_len
    )
    .into();
    let on_select_lane = handlers.on_select_queue_lane.clone();
    let audio_click = {
        let on_select_lane = on_select_lane.clone();
        move |event: &ClickEvent, window: &mut Window, app: &mut App| {
            on_select_lane(QueueLane::Audio, event, window, app);
        }
    };
    let video_click = {
        let on_select_lane = on_select_lane.clone();
        move |event: &ClickEvent, window: &mut Window, app: &mut App| {
            on_select_lane(QueueLane::Video, event, window, app);
        }
    };
    let hint: SharedString = i18n::PLAYLIST_HINT().into();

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
                        .flex()
                        .items_center()
                        .gap(space(SPACE_2))
                        .child(
                            div()
                                .text_size(font_size(FONT_BRAND))
                                .text_color(theme.text_primary())
                                .child(heading),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space(SPACE_2))
                                .child(lane_tab(
                                    "playlist-lane-audio",
                                    audio_tab_label,
                                    snapshot.queue_lane == QueueLane::Audio,
                                    theme,
                                    audio_click,
                                ))
                                .child(lane_tab(
                                    "playlist-lane-video",
                                    video_tab_label,
                                    snapshot.queue_lane == QueueLane::Video,
                                    theme,
                                    video_click,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space(SPACE_2))
                        .child(action_button(
                            "playlist-open-files",
                            i18n::BTN_OPEN_FILES(),
                            theme,
                            handlers.on_open_files.clone(),
                        ))
                        .child(clear_button(theme, handlers.on_clear_queue)),
                ),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(hint),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(size_px(0.0))
                .gap(space(SPACE_2))
                .child(queue_list(
                    &snapshot.queue,
                    handlers.on_queue_select,
                    QueueEditHandlers {
                        on_remove: handlers.on_queue_remove.clone(),
                        on_move: handlers.on_queue_move.clone(),
                        on_play_next: handlers.on_queue_play_next.clone(),
                    },
                )),
        )
}

fn clear_button(
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    action_button(
        "playlist-clear-queue",
        i18n::BTN_CLEAR_QUEUE(),
        theme,
        std::rc::Rc::new(on_click),
    )
}

fn lane_tab(
    id: &'static str,
    label: SharedString,
    selected: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(space(SPACE_2))
        .py(space(SPACE_1))
        .rounded(radius(RADIUS_MD))
        .bg(if selected {
            theme.accent()
        } else {
            theme.bg_tertiary()
        })
        .border_1()
        .border_color(if selected {
            theme.accent()
        } else {
            theme.bg_tertiary()
        })
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(theme.accent()))
        .text_size(font_size(FONT_CAPTION))
        .text_color(if selected {
            theme.text_primary()
        } else {
            theme.text_secondary()
        })
        .cursor_pointer()
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .on_click(on_click)
        .child(label)
}

fn action_button(
    id: &'static str,
    label: &'static str,
    theme: Theme,
    on_click: ClickHandler,
) -> impl IntoElement {
    div()
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .border_1()
        .border_color(theme.bg_tertiary())
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(theme.accent()))
        .text_size(font_size(FONT_BODY))
        .text_color(theme.text_primary())
        .hover(|style| style.opacity(0.9))
        .active(|style| style.opacity(0.75))
        .cursor_pointer()
        .child(label)
        .on_click(move |event, window, cx| on_click(event, window, cx))
}
