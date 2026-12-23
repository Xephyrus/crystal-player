//! In-memory media engine used for UI and application development.

use crystal_player_common::{DEFAULT_PLAYBACK_SPEED, DEFAULT_VOLUME, MAX_VOLUME, MIN_VOLUME};
use crystal_player_domain::{MediaItem, MediaSource, PlaybackState};
use std::time::Duration;
use tracing::{debug, info};

use crate::{EngineError, MediaEngine};

/// A deterministic mock engine that does not depend on libmpv.
#[derive(Debug)]
pub struct MockEngine {
    state: PlaybackState,
    current_media: Option<MediaItem>,
    position: Duration,
    duration: Option<Duration>,
    volume: f32,
    speed: f64,
    is_muted: bool,
}

impl Default for MockEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MockEngine {
    /// Creates a new idle mock engine.
    pub fn new() -> Self {
        Self {
            state: PlaybackState::Idle,
            current_media: None,
            position: Duration::ZERO,
            duration: None,
            volume: DEFAULT_VOLUME,
            speed: DEFAULT_PLAYBACK_SPEED,
            is_muted: false,
        }
    }

    /// Returns the currently loaded media item, if any.
    pub fn current_media(&self) -> Option<&MediaItem> {
        self.current_media.as_ref()
    }
}

impl MediaEngine for MockEngine {
    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        self.state = PlaybackState::Loading;
        debug!(source = ?source, "mock engine loading media");

        let media = match source {
            MediaSource::File(path) => MediaItem::from_file_path(path.clone()),
            MediaSource::Url(url) => MediaItem {
                id: url.as_str().into(),
                source: source.clone(),
                title: source.display_label(),
                duration: Some(Duration::from_secs(180)),
                thumbnail: None,
            },
        };

        let duration = media.duration.unwrap_or(Duration::from_secs(180));
        self.current_media = Some(media);
        self.duration = Some(duration);
        self.position = Duration::ZERO;
        self.state = PlaybackState::Paused;

        info!("mock engine media loaded");
        Ok(())
    }

    fn play(&mut self) -> Result<(), EngineError> {
        if self.current_media.is_none() {
            return Err(EngineError::InvalidState("no media loaded".to_owned()));
        }

        self.state = PlaybackState::Playing;
        debug!("mock engine playing");
        Ok(())
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        if !matches!(
            self.state,
            PlaybackState::Playing | PlaybackState::Buffering | PlaybackState::Seeking
        ) {
            return Err(EngineError::InvalidState(
                "cannot pause in current state".to_owned(),
            ));
        }

        self.state = PlaybackState::Paused;
        debug!("mock engine paused");
        Ok(())
    }

    fn stop(&mut self) -> Result<(), EngineError> {
        if self.current_media.is_none() {
            self.state = PlaybackState::Idle;
            self.position = Duration::ZERO;
            return Ok(());
        }

        self.state = PlaybackState::Stopped;
        self.position = Duration::ZERO;
        debug!("mock engine stopped");
        Ok(())
    }

    fn seek(&mut self, position: Duration) -> Result<(), EngineError> {
        if self.current_media.is_none() {
            return Err(EngineError::InvalidState("no media loaded".to_owned()));
        }

        let duration = self.duration.unwrap_or(Duration::ZERO);
        self.position = position.min(duration);
        if matches!(self.state, PlaybackState::Ended) && self.position < duration {
            self.state = PlaybackState::Paused;
        }
        debug!(?position, "mock engine seeked");
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), EngineError> {
        if !(MIN_VOLUME..=MAX_VOLUME).contains(&volume) {
            return Err(EngineError::InvalidVolume(format!(
                "volume {volume} is outside {MIN_VOLUME}..={MAX_VOLUME}"
            )));
        }

        self.volume = volume;
        debug!(volume, "mock engine volume updated");
        Ok(())
    }

    fn set_speed(&mut self, speed: f64) -> Result<(), EngineError> {
        if !(0.25..=4.0).contains(&speed) {
            return Err(EngineError::InvalidSpeed(format!(
                "speed {speed} is outside 0.25..=4.0"
            )));
        }

        self.speed = speed;
        debug!(speed, "mock engine speed updated");
        Ok(())
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), EngineError> {
        self.is_muted = muted;
        debug!(muted, "mock engine mute updated");
        Ok(())
    }

    fn get_position(&self) -> Duration {
        self.position
    }

    fn get_duration(&self) -> Option<Duration> {
        self.duration
    }

    fn get_state(&self) -> PlaybackState {
        self.state
    }

    fn get_volume(&self) -> f32 {
        self.volume
    }

    fn get_speed(&self) -> f64 {
        self.speed
    }

    fn is_muted(&self) -> bool {
        self.is_muted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_reject_invalid_volume() {
        let mut engine = MockEngine::new();
        let result = engine.set_volume(1.5);
        assert!(matches!(result, Err(EngineError::InvalidVolume(_))));
    }

    #[test]
    fn should_transition_from_idle_to_paused_on_load() {
        let mut engine = MockEngine::new();
        let source = MediaSource::from_file("demo.mp3");
        engine.load(&source).expect("load should succeed");
        assert_eq!(engine.get_state(), PlaybackState::Paused);
        assert!(engine.current_media().is_some());
    }

    #[test]
    fn should_play_and_pause_loaded_media() {
        let mut engine = MockEngine::new();
        engine
            .load(&MediaSource::from_url("https://example.com/a.mp4"))
            .expect("load");
        engine.play().expect("play");
        assert!(engine.get_state().is_playing());
        engine.pause().expect("pause");
        assert_eq!(engine.get_state(), PlaybackState::Paused);
    }

    #[test]
    fn should_reject_play_without_media() {
        let mut engine = MockEngine::new();
        let result = engine.play();
        assert!(matches!(result, Err(EngineError::InvalidState(_))));
    }
}
