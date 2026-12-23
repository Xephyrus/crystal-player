//! History page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn history_view() -> impl IntoElement {
    empty_state(
        "History",
        "Playback history and resume points will appear here.",
    )
}
