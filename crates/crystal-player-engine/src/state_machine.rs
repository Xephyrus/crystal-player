//! Pure playback-state derivation shared by engine backends.
//!
//! This lives outside the libmpv adapter so the state rules can be unit-tested
//! without a native library.

use crystal_player_domain::PlaybackState;

/// Derives the lifecycle state from engine-agnostic playback flags.
pub(crate) fn playback_state_from_flags(
    has_media: bool,
    paused: bool,
    eof_reached: bool,
) -> PlaybackState {
    if !has_media {
        return PlaybackState::Idle;
    }
    if eof_reached {
        return PlaybackState::Ended;
    }
    if paused {
        PlaybackState::Paused
    } else {
        PlaybackState::Playing
    }
}

/// Keeps explicit terminal states from being clobbered by passive flag refreshes.
///
/// On the mpv side `Stopped` looks like "paused at zero", and an `Error` can
/// leave the pause flag unchanged. Property notifications and periodic
/// refreshes would otherwise turn those states into `Paused`/`Playing`.
/// Only a successful explicit playback command (`force == true`) may clear them.
pub(crate) fn preserve_terminal_state(
    current: PlaybackState,
    derived: PlaybackState,
    force: bool,
) -> PlaybackState {
    if force {
        return derived;
    }
    match (current, derived) {
        (PlaybackState::Stopped, PlaybackState::Paused)
        | (PlaybackState::Error, PlaybackState::Paused | PlaybackState::Playing) => current,
        _ => derived,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_derive_idle_without_media() {
        assert_eq!(
            playback_state_from_flags(false, false, false),
            PlaybackState::Idle
        );
        assert_eq!(
            playback_state_from_flags(false, true, true),
            PlaybackState::Idle
        );
    }

    #[test]
    fn should_derive_ended_before_paused_or_playing() {
        assert_eq!(
            playback_state_from_flags(true, true, true),
            PlaybackState::Ended
        );
        assert_eq!(
            playback_state_from_flags(true, false, true),
            PlaybackState::Ended
        );
    }

    #[test]
    fn should_derive_paused_or_playing_from_pause_flag() {
        assert_eq!(
            playback_state_from_flags(true, true, false),
            PlaybackState::Paused
        );
        assert_eq!(
            playback_state_from_flags(true, false, false),
            PlaybackState::Playing
        );
    }

    #[test]
    fn should_keep_stopped_across_passive_paused_refreshes() {
        let derived = preserve_terminal_state(PlaybackState::Stopped, PlaybackState::Paused, false);
        assert_eq!(derived, PlaybackState::Stopped);
    }

    #[test]
    fn should_keep_error_across_passive_refreshes() {
        assert_eq!(
            preserve_terminal_state(PlaybackState::Error, PlaybackState::Paused, false),
            PlaybackState::Error
        );
        assert_eq!(
            preserve_terminal_state(PlaybackState::Error, PlaybackState::Playing, false),
            PlaybackState::Error
        );
    }

    #[test]
    fn should_clear_terminal_state_on_forced_command() {
        assert_eq!(
            preserve_terminal_state(PlaybackState::Stopped, PlaybackState::Playing, true),
            PlaybackState::Playing
        );
        assert_eq!(
            preserve_terminal_state(PlaybackState::Error, PlaybackState::Playing, true),
            PlaybackState::Playing
        );
    }

    #[test]
    fn should_not_make_ended_sticky() {
        assert_eq!(
            preserve_terminal_state(PlaybackState::Ended, PlaybackState::Paused, false),
            PlaybackState::Paused
        );
    }
}
