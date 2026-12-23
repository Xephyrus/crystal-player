//! Home page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn home_view() -> impl IntoElement {
    empty_state("Home", "Recent playback and quick access will appear here.")
}
