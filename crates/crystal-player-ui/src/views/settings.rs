//! Settings page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn settings_view() -> impl IntoElement {
    empty_state(
        "Settings",
        "Playback and interface preferences will be configured here.",
    )
}
