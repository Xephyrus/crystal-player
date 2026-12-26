//! Application services, commands, and coordinated state.

pub mod commands;
pub mod diagnostics;
pub mod settings;
pub mod state;
pub mod status_messages;

pub use commands::{LibraryScanScope, PlaybackCommand, PlaybackCommandError};
pub use crystal_player_common::has_video_extension;
pub use crystal_player_domain::LocalMediaMetadata;
pub use crystal_player_domain::{MediaTrack, MediaTrackKind, PlaybackState};
pub use crystal_player_engine::VideoTarget;
pub use settings::{AppSettings, PlaybackAdvanceMode, UiAppearance, UiLocale, WindowGeometry};
pub use state::{
    AppState, HistoryEntryView, LibraryEntryView, LibraryLanes, NavigationSection, NavigationState,
    PlaybackSnapshot, QueueEntryView, QueueLane, ScanPhaseView, ScanProgressView, format_clock,
};
