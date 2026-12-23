//! Application services, commands, and coordinated state.

pub mod commands;
pub mod state;

pub use commands::{LibraryScanScope, PlaybackCommand, PlaybackCommandError};
pub use state::{
    AppState, HistoryEntryView, LibraryEntryView, NavigationSection, NavigationState,
    PlaybackSnapshot, QueueEntryView, format_clock,
};
