//! Application command types.

use crate::settings::{PlaybackAdvanceMode, UiAppearance, UiLocale};
use crate::state::QueueLane;
use crystal_player_domain::{LibraryError, QueueError};
use crystal_player_engine::{EngineError, VideoTarget};
use std::path::PathBuf;
use std::time::Duration;
use thiserror::Error;

/// Folder scope for a media-library scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryScanScope {
    /// The platform's conventional per-user Music folder.
    MusicFolder,
    /// The repository's bundled demo media folder.
    DemoFolder,
    /// An explicit folder chosen by the user or by tests.
    Folder(PathBuf),
}

/// Playback-oriented commands issued by the UI shell.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackCommand {
    /// Start or resume playback.
    Play,
    /// Pause playback.
    Pause,
    /// Stop playback.
    Stop,
    /// Cancel an in-flight non-blocking media load.
    CancelLoad,
    /// Toggle between play and pause.
    TogglePlayPause,
    /// Seek to an absolute position (frame-accurate).
    Seek(Duration),
    /// Seek by a signed offset (clamped to media bounds).
    SeekBy(i64),
    /// Set absolute volume in `0.0..=1.0`.
    SetVolume(f32),
    /// Adjust volume by a delta, clamped to `0.0..=1.0`.
    AdjustVolume(f32),
    /// Set mute state.
    SetMuted(bool),
    /// Toggle mute state.
    ToggleMute,
    /// Set absolute playback speed multiplier.
    SetSpeed(f64),
    /// Cycle to the next playback-speed preset.
    CycleSpeedForward,
    /// Cycle to the previous playback-speed preset.
    CycleSpeedBackward,
    /// Load the demo media, enqueue it, and select it.
    LoadDemo,
    /// Play the next queue item.
    PlayNext,
    /// Play the previous queue item.
    PlayPrevious,
    /// Play a specific queue index.
    PlayQueueIndex(usize),
    /// Clear the in-memory queue (does not stop the engine).
    ClearQueue,
    /// Remove one row from the active queue.
    RemoveQueueIndex(usize),
    /// Move a row inside the active queue (queue editing).
    MoveQueueIndex { from: usize, to: usize },
    /// Move a row to immediately after the current row in the active queue.
    PlayQueueIndexNext(usize),
    /// Add a library item to its matching queue lane.
    QueueLibraryItem { id: i64, play_next: bool },
    /// Add a history item to its matching queue lane.
    QueueHistoryItem { id: i64, play_next: bool },
    /// Enqueue local audio files and play the first one.
    OpenPaths(Vec<PathBuf>),
    /// Enqueue an http(s) URL and play it.
    OpenUrl(String),
    /// Scan an audio folder in the background and upsert results into the library.
    ScanLibrary(LibraryScanScope),
    /// Cooperatively cancel the active library scan.
    CancelLibraryScan,
    /// Load and play a media-library row by id.
    PlayLibraryItem(i64),
    /// Load and play a playback-history row by id.
    PlayHistoryItem(i64),
    /// Delete one playback-history row by id.
    DeleteHistoryItem(i64),
    /// Clear all playback history.
    ClearHistory,
    /// Add or remove a library item from favorites by id.
    ToggleFavorite(i64),
    /// Unregister a media-library row without deleting the file on disk.
    RemoveLibraryItem(i64),
    /// Bind or clear the native video embed host (Windows HWND child).
    SetVideoTarget(Option<VideoTarget>),
    /// Select an audio track by engine track id.
    SelectAudioTrack(i64),
    /// Select a subtitle track, or pass `None` for subtitles off.
    SelectSubtitleTrack(Option<i64>),
    /// Add an external subtitle file and select it.
    AddSubtitleFile(PathBuf),
    /// Save the current decoded video frame as the current media's cover.
    CaptureFrameAsCover,
    /// Switch the viewed / active audio-video queue lane without loading media.
    SelectQueueLane(QueueLane),
    /// Update the UI language.
    SetLocale(UiLocale),
    /// Update dark / light / system appearance.
    SetAppearance(UiAppearance),
    /// Update the unified end-of-item advance mode.
    SetAdvanceMode(PlaybackAdvanceMode),
}

/// Errors returned while handling playback commands.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlaybackCommandError {
    /// No media is available for the requested command.
    #[error("no media is loaded")]
    NoMedia,
    /// Queue navigation failed.
    #[error(transparent)]
    Queue(#[from] QueueError),
    /// The underlying engine rejected the command.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// The media library rejected the command.
    #[error(transparent)]
    Library(#[from] LibraryError),
    /// A settings change was applied in memory but its write failed.
    #[error("{0}")]
    Settings(String),
}
