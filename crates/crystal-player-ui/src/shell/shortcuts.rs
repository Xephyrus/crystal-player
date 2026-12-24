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
        GoHome,
        GoPlayer,
        GoLibrary,
        GoPlaylist,
        GoHistory,
        GoFavorites,
        GoSettings,
    ]
);
