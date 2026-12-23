//! Root application state.

use crystal_player_engine::{MediaEngine, MockEngine};
use tracing::info;

use super::{NavigationSection, NavigationState, PlaybackSnapshot};
use crate::commands::{PlaybackCommand, PlaybackCommandError};

/// Coordinates navigation and playback for the desktop shell.
#[derive(Debug)]
pub struct AppState {
    navigation: NavigationState,
    engine: MockEngine,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Creates application state with a mock media engine.
    pub fn new() -> Self {
        info!("initializing application state with mock engine");
        Self {
            navigation: NavigationState::new(),
            engine: MockEngine::new(),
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

    /// Builds a UI-facing playback snapshot from the engine.
    pub fn playback_snapshot(&self) -> PlaybackSnapshot {
        PlaybackSnapshot {
            state: self.engine.get_state(),
            current_media: self.engine.current_media().cloned(),
            position: self.engine.get_position(),
            duration: self.engine.get_duration(),
            volume: self.engine.get_volume(),
            speed: self.engine.get_speed(),
            is_muted: self.engine.is_muted(),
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
                let source = crystal_player_domain::MediaSource::from_file("demo/sample.mp3");
                self.engine.load(&source)?;
            }
        }

        Ok(())
    }
}
