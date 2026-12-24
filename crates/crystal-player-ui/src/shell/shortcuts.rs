//! Global playback keyboard shortcuts for the shell.

use gpui::actions;

actions!(
    crystal_player_shell,
    [
        TogglePlayPause,
        SeekBackward,
        SeekForward,
        VolumeUp,
        VolumeDown,
        ToggleMute,
        StopPlayback,
        PlayNext,
        PlayPrevious,
        ToggleFullscreen,
        /// Exit fullscreen only (Escape); no-op when already windowed.
        ExitFullscreen,
        CycleSpeedForward,
        CycleSpeedBackward,
        /// Cycle to the next audio track of the loaded media.
        CycleAudioTrack,
        /// Cycle subtitle tracks (Off → first → … → Off).
        CycleSubtitleTrack,
        GoHome,
        GoPlayer,
        GoLibrary,
        GoPlaylist,
        GoHistory,
        GoFavorites,
        GoSettings,
    ]
);
