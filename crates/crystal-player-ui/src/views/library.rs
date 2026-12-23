//! Library page placeholder.

use crate::components::common::empty_state;
use gpui::IntoElement;

pub fn library_view() -> impl IntoElement {
    empty_state(
        "Library",
        "Local media library scanning is planned for a later phase.",
    )
}
