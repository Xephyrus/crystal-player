//! Player page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn player_view() -> impl IntoElement {
    empty_state(
        "Player",
        "Video surface and audio artwork will render here in Phase 2+.",
    )
}
