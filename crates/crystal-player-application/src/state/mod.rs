//! Application-level state aggregates.

mod app_state;
mod navigation;
mod playback_snapshot;

pub use app_state::AppState;
pub use navigation::{NavigationSection, NavigationState};
pub use playback_snapshot::{
    HistoryEntryView, LibraryEntryView, PlaybackSnapshot, QueueEntryView, format_clock,
};
