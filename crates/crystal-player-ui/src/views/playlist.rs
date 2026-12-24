//! Playlist page: in-memory playback queue (Phase 3.2 / 5.1 session restore).

use crate::components::player::queue_list;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_MD, SPACE_2, SPACE_3, SPACE_4, SPACE_6, Theme,
    font_size, radius, space,
};
use crystal_player_application::PlaybackSnapshot;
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
    let theme = Theme;
    let queue_count = snapshot.queue.len();
    let heading: SharedString = format!("Playlist · Queue ({queue_count})").into();
    let hint: SharedString =
        "Session queue is restored on launch (no autoplay). Use Open Files on Library to add tracks."
            .into();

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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space(SPACE_2))
                        .child(action_button(
                            "playlist-open-files",
                            "Open Files",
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
                .gap(space(SPACE_2))
                .child(queue_list(&snapshot.queue, handlers.on_queue_select)),
        )
}

fn clear_button(
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    action_button(
        "playlist-clear-queue",
        "Clear Queue",
        theme,
        std::rc::Rc::new(on_click),
    )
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
        .text_size(font_size(FONT_BODY))
        .text_color(theme.text_primary())
        .hover(|style| style.opacity(0.9))
        .cursor_pointer()
        .child(label)
        .on_click(move |event, window, cx| on_click(event, window, cx))
}
