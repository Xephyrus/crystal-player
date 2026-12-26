//! Application-level state aggregates.

mod app_state;
mod library_io;
mod navigation;
mod playback_snapshot;
mod rules;

pub use app_state::{AppState, LibraryLanes};
pub use navigation::{NavigationSection, NavigationState};
pub use playback_snapshot::{
    HistoryEntryView, LibraryEntryView, PlaybackSnapshot, QueueEntryView, QueueLane, ScanPhaseView,
    ScanProgressView, format_clock,
};
