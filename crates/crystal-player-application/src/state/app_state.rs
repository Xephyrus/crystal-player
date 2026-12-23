//! Root application state.

use crystal_player_common::resolve_demo_media_path;
use crystal_player_domain::{MediaItem, PlaybackQueue, PlaybackState};
use crystal_player_engine::{EngineError, MediaEngine, create_default_engine};
use std::time::Duration;
use tracing::info;

use super::{NavigationSection, NavigationState, PlaybackSnapshot, QueueEntryView};
use crate::commands::{PlaybackCommand, PlaybackCommandError};

/// Coordinates navigation and playback for the desktop shell.
pub struct AppState {
    navigation: NavigationState,
    engine: Box<dyn MediaEngine>,
    queue: PlaybackQueue,
    status_message: Option<String>,
    /// Prevents repeatedly auto-advancing from the same ended index.
    auto_advanced_from: Option<usize>,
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
            .field("queue_len", &self.queue.len())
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
            queue: PlaybackQueue::new(),
            status_message: None,
            auto_advanced_from: None,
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
        self.maybe_auto_advance();

        PlaybackSnapshot {
            state: self.engine.get_state(),
            current_media: self.engine.current_media(),
            position: self.engine.get_position(),
            duration: self.engine.get_duration(),
            volume: self.engine.get_volume(),
            speed: self.engine.get_speed(),
            is_muted: self.engine.is_muted(),
            queue: self.queue_views(),
            has_previous: self.queue.has_previous(),
            has_next: self.queue.has_next(),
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

    /// Executes a playback command against the engine / queue.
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
                } else if let Some(item) = self.queue.current().cloned() {
                    self.load_and_play(&item, true)?;
                } else {
                    return Err(PlaybackCommandError::NoMedia);
                }
            }
            PlaybackCommand::Seek(position) => {
                if self.engine.current_media().is_none() {
                    return Err(PlaybackCommandError::NoMedia);
                }
                self.auto_advanced_from = None;
                self.engine.seek(position)?;
            }
            PlaybackCommand::SeekBy(delta_secs) => {
                if self.engine.current_media().is_none() {
                    return Err(PlaybackCommandError::NoMedia);
                }
                self.auto_advanced_from = None;
                let current = self.engine.get_position();
                let duration = self.engine.get_duration().unwrap_or(current);
                let target = if delta_secs >= 0 {
                    current.saturating_add(Duration::from_secs(delta_secs as u64))
                } else {
                    current.saturating_sub(Duration::from_secs((-delta_secs) as u64))
                };
                self.engine.seek(target.min(duration))?;
            }
            PlaybackCommand::SetVolume(volume) => self.engine.set_volume(volume)?,
            PlaybackCommand::AdjustVolume(delta) => {
                let next = (self.engine.get_volume() + delta).clamp(0.0, 1.0);
                self.engine.set_volume(next)?;
            }
            PlaybackCommand::SetMuted(muted) => self.engine.set_muted(muted)?,
            PlaybackCommand::ToggleMute => {
                let muted = self.engine.is_muted();
                self.engine.set_muted(!muted)?;
            }
            PlaybackCommand::LoadDemo => {
                let path = resolve_demo_media_path().ok_or_else(|| {
                    EngineError::LoadFailed(
                        "demo media not found (expected resources/demo/sample.wav under the workspace)"
                            .into(),
                    )
                })?;
                let item = MediaItem::from_file_path(path);
                self.queue.push(item.clone(), true);
                self.auto_advanced_from = None;
                self.engine.load(&item.source)?;
                self.navigate_to(NavigationSection::Player);
            }
            PlaybackCommand::PlayNext => {
                let item = self.queue.select_next()?.clone();
                self.auto_advanced_from = None;
                self.load_and_play(&item, true)?;
            }
            PlaybackCommand::PlayPrevious => {
                let item = self.queue.select_previous()?.clone();
                self.auto_advanced_from = None;
                self.load_and_play(&item, true)?;
            }
            PlaybackCommand::PlayQueueIndex(index) => {
                let item = self.queue.select(index)?.clone();
                self.auto_advanced_from = None;
                self.load_and_play(&item, true)?;
                self.navigate_to(NavigationSection::Player);
            }
            PlaybackCommand::ClearQueue => {
                self.queue.clear();
                self.auto_advanced_from = None;
            }
        }

        Ok(())
    }

    fn load_and_play(
        &mut self,
        item: &MediaItem,
        autoplay: bool,
    ) -> Result<(), PlaybackCommandError> {
        self.engine.load(&item.source)?;
        if autoplay {
            self.engine.play()?;
        }
        Ok(())
    }

    fn queue_views(&self) -> Vec<QueueEntryView> {
        let current = self.queue.current_index();
        self.queue
            .items()
            .iter()
            .enumerate()
            .map(|(index, item)| QueueEntryView {
                index,
                title: item.title.clone(),
                is_current: current == Some(index),
            })
            .collect()
    }

    fn maybe_auto_advance(&mut self) {
        if self.engine.get_state() != PlaybackState::Ended {
            return;
        }
        let Some(index) = self.queue.current_index() else {
            return;
        };
        if self.auto_advanced_from == Some(index) {
            return;
        }
        if !self.queue.has_next() {
            return;
        }
        self.auto_advanced_from = Some(index);
        if let Ok(item) = self.queue.select_next().cloned() {
            if let Err(error) = self.load_and_play(&item, true) {
                self.status_message = Some(error.to_string());
            }
        }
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
        assert_eq!(snapshot.queue.len(), 1);
        assert!(snapshot.queue[0].is_current);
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

    #[test]
    fn should_seek_and_adjust_volume() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::Seek(Duration::from_secs(30)))
            .expect("seek");
        assert_eq!(state.playback_snapshot().position, Duration::from_secs(30));

        state
            .execute_playback(PlaybackCommand::SeekBy(-10))
            .expect("seek by");
        assert_eq!(state.playback_snapshot().position, Duration::from_secs(20));

        state
            .execute_playback(PlaybackCommand::SetVolume(0.5))
            .expect("volume");
        state
            .execute_playback(PlaybackCommand::AdjustVolume(0.2))
            .expect("adjust volume");
        assert!((state.playback_snapshot().volume - 0.7).abs() < f32::EPSILON);

        state
            .execute_playback(PlaybackCommand::ToggleMute)
            .expect("mute");
        assert!(state.playback_snapshot().is_muted);
    }

    #[test]
    fn should_navigate_queue_next_and_previous() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");
        assert_eq!(state.playback_snapshot().queue.len(), 2);
        assert!(state.playback_snapshot().has_previous);
        assert!(!state.playback_snapshot().has_next);

        state
            .execute_playback(PlaybackCommand::PlayPrevious)
            .expect("previous");
        let snapshot = state.playback_snapshot();
        assert_eq!(snapshot.queue.iter().filter(|e| e.is_current).count(), 1);
        assert!(snapshot.queue[0].is_current);
        assert!(snapshot.has_next);

        state
            .execute_playback(PlaybackCommand::PlayNext)
            .expect("next");
        assert!(state.playback_snapshot().queue[1].is_current);
    }

    #[test]
    fn should_clear_queue_without_stopping_engine() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::TogglePlayPause)
            .expect("play");
        assert!(state.playback_snapshot().is_playing());

        state
            .execute_playback(PlaybackCommand::ClearQueue)
            .expect("clear queue");

        let snapshot = state.playback_snapshot();
        assert!(snapshot.queue.is_empty());
        assert!(snapshot.current_media.is_some());
        assert!(snapshot.is_playing());
    }

    #[test]
    fn should_play_queue_index() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");

        state
            .execute_playback(PlaybackCommand::PlayQueueIndex(0))
            .expect("play index 0");

        let snapshot = state.playback_snapshot();
        assert!(snapshot.queue[0].is_current);
        assert_eq!(snapshot.state, PlaybackState::Playing);
        assert_eq!(state.current_section(), NavigationSection::Player);
    }
}
