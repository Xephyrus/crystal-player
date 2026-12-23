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
        CycleSpeedForward,
        CycleSpeedBackward,
    ]
);
