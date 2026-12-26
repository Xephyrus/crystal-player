//! Favorites page: library rows whose star is enabled.

use super::FavoritesHandlers;
use super::library::library_row;
use crate::components::common::{empty_state, list_page_chrome};
use crate::i18n;
use crate::theme::size_px;
use crystal_player_application::PlaybackSnapshot;
use gpui::{AnyElement, IntoElement, SharedString, prelude::*, uniform_list};

/// Renders favorited library items with the same play/star row as Library.
pub fn favorites_view(
    snapshot: &PlaybackSnapshot,
    handlers: FavoritesHandlers,
) -> impl IntoElement {
    let favorites: Vec<_> = snapshot
        .library
        .iter()
        .filter(|entry| entry.is_favorite)
        .collect();
    let count = favorites.len();
    let heading: SharedString = format!("{} ({count})", i18n::PAGE_FAVORITES()).into();

    let body = if count == 0 {
        empty_state(i18n::FAVORITES_EMPTY_TITLE(), i18n::FAVORITES_EMPTY_BODY()).into_any_element()
    } else {
        let entries: Vec<_> = favorites.iter().map(|entry| (*entry).clone()).collect();
        let on_play = handlers.on_play_library.clone();
        let on_favorite = handlers.on_toggle_favorite.clone();
        let on_add = handlers.on_add_library_to_queue.clone();
        let on_next = handlers.on_play_next_library.clone();
        let on_reveal = handlers.on_reveal_library.clone();
        let on_remove = handlers.on_remove_library.clone();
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

    list_page_chrome(heading, i18n::FAVORITES_HINT(), None, body)
}
