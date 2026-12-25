//! Favorites page: library rows whose star is enabled.

use super::IdClickHandler;
use super::library::library_row;
use crate::i18n;
use crate::theme::{
    FONT_BRAND, FONT_CAPTION, SPACE_2, SPACE_4, SPACE_6, Theme, font_size, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{AnyElement, IntoElement, SharedString, div, prelude::*, uniform_list};

/// Renders favorited library items with the same play/star row as Library.
pub fn favorites_view(
    snapshot: &PlaybackSnapshot,
    on_play_library: IdClickHandler,
    on_toggle_favorite: IdClickHandler,
    on_add_library_to_queue: IdClickHandler,
    on_play_next_library: IdClickHandler,
    on_reveal_library: IdClickHandler,
    on_remove_library: IdClickHandler,
) -> impl IntoElement {
    let theme = Theme::current();
    let favorites: Vec<_> = snapshot
        .library
        .iter()
        .filter(|entry| entry.is_favorite)
        .collect();
    let count = favorites.len();
    let heading: SharedString = format!("{} ({count})", i18n::PAGE_FAVORITES()).into();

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
                    .child(i18n::FAVORITES_EMPTY_TITLE()),
            )
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(i18n::FAVORITES_EMPTY_BODY()),
            )
            .into_any_element()
    } else {
        let entries: Vec<_> = favorites.iter().map(|entry| (*entry).clone()).collect();
        let on_play = on_play_library.clone();
        let on_favorite = on_toggle_favorite.clone();
        let on_add = on_add_library_to_queue.clone();
        let on_next = on_play_next_library.clone();
        let on_reveal = on_reveal_library.clone();
        let on_remove = on_remove_library.clone();
        uniform_list(
            "favorites-list",
            entries.len(),
            move |range, _window, _cx| {
                range
                    .filter_map(|index| {
                        entries.get(index).map(|entry| {
                            library_row(
                                entry,
                                on_play.clone(),
                                on_favorite.clone(),
                                on_add.clone(),
                                on_next.clone(),
                                on_reveal.clone(),
                                on_remove.clone(),
                            )
                        })
                    })
                    .collect::<Vec<AnyElement>>()
            },
        )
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
                .text_size(font_size(FONT_BRAND))
                .text_color(theme.text_primary())
                .child(heading),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(i18n::FAVORITES_HINT()),
        )
        .child(body)
}
