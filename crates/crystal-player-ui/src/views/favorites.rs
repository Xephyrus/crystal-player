//! Favorites page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn favorites_view() -> impl IntoElement {
    empty_state("Favorites", "Favorite media items will be listed here.")
}
