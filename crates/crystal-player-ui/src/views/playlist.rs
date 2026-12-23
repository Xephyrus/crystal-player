//! Playlist page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn playlist_view() -> impl IntoElement {
    empty_state(
        "Playlist",
        "Playlist management will be available in a later phase.",
    )
}
