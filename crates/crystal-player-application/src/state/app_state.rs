//! Root application state.

use crystal_player_common::resolve_demo_media_path;
use crystal_player_engine::{EngineError, MediaEngine, create_default_engine};
use tracing::info;

use super::{NavigationSection, NavigationState, PlaybackSnapshot};
use crate::commands::{PlaybackCommand, PlaybackCommandError};

/// Coordinates navigation and playback for the desktop shell.
pub struct AppState {
    navigation: NavigationState,
    engine: Box<dyn MediaEngine>,
    status_message: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("navigation", &self.navigation)
            .field("status_message", &self.status_message)
            .field("playback", &self.engine.get_state())
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// Creates application state with the process-default media engine.
    pub fn new() -> Self {
        let created = create_default_engine();
        let mut state = Self::with_engine(created.engine);
        if let Some(notice) = created.startup_notice {
            state.status_message = Some(notice);
        }
        state
    }

    /// Creates application state around an injected media engine.
    pub fn with_engine(engine: Box<dyn MediaEngine>) -> Self {
        info!("initializing application state");
        Self {
            navigation: NavigationState::new(),
            engine,
            status_message: None,
        }
    }

    /// Returns the navigation state.
    pub fn navigation(&self) -> &NavigationState {
        &self.navigation
    }

    /// Returns a mutable navigation state.
    pub fn navigation_mut(&mut self) -> &mut NavigationState {
        &mut self.navigation
    }

    /// Navigates to the given shell section.
    pub fn navigate_to(&mut self, section: NavigationSection) {
        info!(section = section.label(), "navigating");
        self.navigation.navigate_to(section);
    }

    /// Returns the active navigation section.
    pub fn current_section(&self) -> NavigationSection {
        self.navigation.current()
    }

    /// Latest user-visible playback status or error, if any.
    pub fn status_message(&self) -> Option<&str> {
        self.status_message.as_deref()
    }

    /// Clears any user-visible status message.
    pub fn clear_status_message(&mut self) {
        self.status_message = None;
    }

    /// Stores a user-visible status message.
    pub fn set_status_message(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
    }

    /// Builds a UI-facing playback snapshot from the engine.
    pub fn playback_snapshot(&mut self) -> PlaybackSnapshot {
        self.engine.poll();
        if let Some(error) = self.engine.take_runtime_error() {
            self.status_message = Some(error);
        }

        PlaybackSnapshot {
            state: self.engine.get_state(),
            current_media: self.engine.current_media(),
            position: self.engine.get_position(),
            duration: self.engine.get_duration(),
            volume: self.engine.get_volume(),
            speed: self.engine.get_speed(),
            is_muted: self.engine.is_muted(),
        }
    }

    /// Executes a playback command and records a status message on failure.
    pub fn dispatch_playback(
        &mut self,
        command: PlaybackCommand,
    ) -> Result<(), PlaybackCommandError> {
        match self.execute_playback(command) {
            Ok(()) => {
                self.status_message = None;
                Ok(())
            }
            Err(error) => {
                self.status_message = Some(error.to_string());
                Err(error)
            }
        }
    }

    /// Executes a playback command against the engine.
    pub fn execute_playback(
        &mut self,
        command: PlaybackCommand,
    ) -> Result<(), PlaybackCommandError> {
        match command {
            PlaybackCommand::Play => self.engine.play()?,
            PlaybackCommand::Pause => self.engine.pause()?,
            PlaybackCommand::Stop => self.engine.stop()?,
            PlaybackCommand::TogglePlayPause => {
                if self.engine.get_state().is_playing() {
                    self.engine.pause()?;
                } else if self.engine.current_media().is_some() {
                    self.engine.play()?;
                } else {
                    return Err(PlaybackCommandError::NoMedia);
                }
            }
            PlaybackCommand::SetVolume(volume) => self.engine.set_volume(volume)?,
            PlaybackCommand::SetMuted(muted) => self.engine.set_muted(muted)?,
            PlaybackCommand::LoadDemo => {
                let path = resolve_demo_media_path().ok_or_else(|| {
                    EngineError::LoadFailed(
                        "demo media not found (expected resources/demo/sample.wav under the workspace)"
                            .into(),
                    )
                })?;
                let source = crystal_player_domain::MediaSource::from_file(path);
                self.engine.load(&source)?;
                self.navigate_to(NavigationSection::Player);
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crystal_player_domain::PlaybackState;
    use crystal_player_engine::MockEngine;
    use std::time::Duration;

    fn test_state() -> AppState {
        AppState::with_engine(Box::new(MockEngine::new()))
    }

    #[test]
    fn should_load_demo_and_navigate_to_player() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");

        assert_eq!(state.current_section(), NavigationSection::Player);

        let snapshot = state.playback_snapshot();
        assert!(snapshot.current_media.is_some());
        assert_eq!(snapshot.state, PlaybackState::Paused);
        assert_eq!(snapshot.duration, Some(Duration::from_secs(180)));
        assert_eq!(
            snapshot
                .current_media
                .as_ref()
                .and_then(|media| media.duration),
            Some(Duration::from_secs(180))
        );
    }

    #[test]
    fn should_reject_toggle_without_media_and_record_status() {
        let mut state = test_state();
        let error = state
            .dispatch_playback(PlaybackCommand::TogglePlayPause)
            .expect_err("toggle without media");

        assert_eq!(error, PlaybackCommandError::NoMedia);
        assert_eq!(state.status_message(), Some("no media is loaded"));
    }

    #[test]
    fn should_toggle_play_pause_after_load() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("play");
        assert!(state.playback_snapshot().is_playing());

        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("pause");
        assert_eq!(state.playback_snapshot().state, PlaybackState::Paused);
    }

    #[test]
    fn should_clear_status_message_after_successful_command() {
        let mut state = test_state();
        let _ = state.dispatch_playback(PlaybackCommand::TogglePlayPause);
        assert!(state.status_message().is_some());

        state
            .dispatch_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        assert!(state.status_message().is_none());
    }
}
