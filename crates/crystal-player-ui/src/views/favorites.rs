//! Favorites page: library rows whose star is enabled.

use super::IdClickHandler;
use super::library::library_row;
use crate::theme::{
    FONT_BRAND, FONT_CAPTION, SPACE_1, SPACE_2, SPACE_4, SPACE_6, Theme, font_size, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{IntoElement, SharedString, div, prelude::*};

/// Renders favorited library items with the same play/star row as Library.
pub fn favorites_view(
    snapshot: &PlaybackSnapshot,
    on_play_library: IdClickHandler,
    on_toggle_favorite: IdClickHandler,
) -> impl IntoElement {
    let theme = Theme;
    let favorites: Vec<_> = snapshot
        .library
        .iter()
        .filter(|entry| entry.is_favorite)
        .collect();
    let count = favorites.len();
    let heading: SharedString = format!("Favorites ({count})").into();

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
                    .child("No favorites yet"),
            )
            .child(
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child("Use the ☆ button on a Library row to add an item here."),
            )
            .into_any_element()
    } else {
        let rows = favorites
            .iter()
            .map(|entry| library_row(entry, on_play_library.clone(), on_toggle_favorite.clone()))
            .collect::<Vec<_>>();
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
                .child("Click a row to play it; the star removes it from favorites."),
        )
        .child(body)
}
