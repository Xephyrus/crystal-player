//! In-memory media engine used for UI and application development.

use crystal_player_common::{
    DEFAULT_PLAYBACK_SPEED, DEFAULT_VOLUME, MAX_PLAYBACK_SPEED, MAX_VOLUME, MIN_PLAYBACK_SPEED,
    MIN_VOLUME,
};
use crystal_player_domain::{MediaItem, MediaSource, MediaTrack, MediaTrackKind, PlaybackState};
use std::time::{Duration, Instant};
use tracing::{debug, info};

use crate::{EngineError, MediaEngine};

const DEFAULT_MOCK_DURATION: Duration = Duration::from_secs(180);

/// A deterministic mock engine that does not depend on libmpv.
///
/// While [`PlaybackState::Playing`], position advances based on wall-clock time
/// and the configured playback speed so the UI can refresh progress without a
/// real decoder.
#[derive(Debug)]
pub struct MockEngine {
    state: PlaybackState,
    current_media: Option<MediaItem>,
    /// Frozen position when not actively playing.
    position: Duration,
    duration: Option<Duration>,
    volume: f32,
    speed: f64,
    is_muted: bool,
    /// Simulated engine-confirmed video track (for lane-migration tests).
    has_video_track: bool,
    /// Selectable track fixtures (empty by default; tests may seed them).
    tracks: Vec<MediaTrack>,
    /// Wall-clock anchor used to compute live position while playing.
    playing_since: Option<Instant>,
    /// When `Some(false)`, [`Self::get_duration`] returns `None` even if a
    /// duration was stored on load — simulates streams that publish duration
    /// after load finish.
    duration_ready: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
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
            has_video_track: false,
            tracks: Vec::new(),
            playing_since: None,
            duration_ready: None,
        }
    }

    /// Simulates an engine-confirmed video track without changing load/play
    /// behavior. Used by lane-classification tests.
    pub fn with_video_track(mut self, has_video_track: bool) -> Self {
        self.has_video_track = has_video_track;
        self
    }

    /// Holds duration back until the shared flag becomes `true`.
    pub fn with_duration_gate(
        mut self,
        ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        self.duration_ready = Some(ready);
        self
    }

    /// Seeds track fixtures so track-selection commands can be tested without
    /// a real libmpv instance.
    pub fn with_tracks(mut self, tracks: Vec<MediaTrack>) -> Self {
        self.tracks = tracks;
        self
    }

    fn freeze_position(&mut self) {
        if let Some(started) = self.playing_since.take() {
            let elapsed = started.elapsed().mul_f64(self.speed.max(0.0));
            self.position = self.clamp_position(self.position.saturating_add(elapsed));
        }
    }

    fn clamp_position(&self, position: Duration) -> Duration {
        match self.duration {
            Some(duration) => position.min(duration),
            None => position,
        }
    }

    fn live_position(&self) -> Duration {
        let mut position = self.position;
        if let Some(started) = self.playing_since {
            let elapsed = started.elapsed().mul_f64(self.speed.max(0.0));
            position = self.clamp_position(position.saturating_add(elapsed));
        }
        position
    }

    fn maybe_finish_playback(&mut self) {
        let Some(duration) = self.duration else {
            return;
        };
        if self.live_position() >= duration && matches!(self.state, PlaybackState::Playing) {
            self.freeze_position();
            self.position = duration;
            self.state = PlaybackState::Ended;
            debug!("mock engine reached end of media");
        }
    }
}

impl MediaEngine for MockEngine {
    fn video_size(&self) -> Option<(u32, u32)> {
        self.has_video_track.then_some((320, 180))
    }

    fn has_video_track(&self) -> bool {
        self.has_video_track
    }

    fn tracks(&self) -> Vec<MediaTrack> {
        self.tracks.clone()
    }

    fn select_audio_track(&mut self, track_id: i64) -> Result<(), EngineError> {
        if !self
            .tracks
            .iter()
            .any(|track| track.kind == MediaTrackKind::Audio && track.id == track_id)
        {
            return Err(EngineError::InvalidState(format!(
                "audio track {track_id} not found"
            )));
        }
        for track in &mut self.tracks {
            if track.kind == MediaTrackKind::Audio {
                track.selected = track.id == track_id;
            }
        }
        Ok(())
    }

    fn select_subtitle_track(&mut self, track_id: Option<i64>) -> Result<(), EngineError> {
        if let Some(track_id) = track_id {
            if !self
                .tracks
                .iter()
                .any(|track| track.kind == MediaTrackKind::Subtitle && track.id == track_id)
            {
                return Err(EngineError::InvalidState(format!(
                    "subtitle track {track_id} not found"
                )));
            }
        }
        for track in &mut self.tracks {
            if track.kind == MediaTrackKind::Subtitle {
                track.selected = Some(track.id) == track_id;
            }
        }
        Ok(())
    }

    fn add_subtitle_file(&mut self, path: &std::path::Path) -> Result<(), EngineError> {
        let next_id = self
            .tracks
            .iter()
            .filter(|track| track.kind == MediaTrackKind::Subtitle)
            .map(|track| track.id)
            .max()
            .unwrap_or(0)
            + 1;
        for track in &mut self.tracks {
            if track.kind == MediaTrackKind::Subtitle {
                track.selected = false;
            }
        }
        self.tracks.push(MediaTrack {
            id: next_id,
            kind: MediaTrackKind::Subtitle,
            title: path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_owned),
            language: None,
            codec: None,
            selected: true,
            external: true,
        });
        Ok(())
    }

    fn save_video_frame(&mut self, path: &std::path::Path) -> Result<(), EngineError> {
        std::fs::write(path, b"\x89PNG\r\n\x1a\nmock-frame").map_err(|error| {
            EngineError::PlaybackFailed(format!("mock frame save failed: {error}"))
        })
    }

    fn load(&mut self, source: &MediaSource) -> Result<(), EngineError> {
        self.freeze_position();
        self.state = PlaybackState::Loading;
        debug!(source = ?source, "mock engine loading media");

        let mut media = match source {
            MediaSource::File(path) => MediaItem::from_file_path(path.clone()),
            MediaSource::Url(url) => MediaItem {
                id: url.as_str().into(),
                source: source.clone(),
                title: source.display_label(),
                duration: Some(DEFAULT_MOCK_DURATION),
                thumbnail: None,
            },
        };

        if media.duration.is_none() {
            media.duration = Some(DEFAULT_MOCK_DURATION);
        }

        let duration = media.duration.unwrap_or(DEFAULT_MOCK_DURATION);
        self.current_media = Some(media);
        self.duration = Some(duration);
        self.position = Duration::ZERO;
        self.playing_since = None;
        self.state = PlaybackState::Paused;

        info!(?duration, "mock engine media loaded");
        Ok(())
    }

    fn play(&mut self) -> Result<(), EngineError> {
        if self.current_media.is_none() {
            return Err(EngineError::InvalidState("no media loaded".to_owned()));
        }

        self.maybe_finish_playback();
        if matches!(self.state, PlaybackState::Ended) {
            self.position = Duration::ZERO;
        }

        self.freeze_position();
        self.state = PlaybackState::Playing;
        self.playing_since = Some(Instant::now());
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

        self.freeze_position();
        self.state = PlaybackState::Paused;
        debug!("mock engine paused");
        Ok(())
    }

    fn stop(&mut self) -> Result<(), EngineError> {
        self.freeze_position();
        self.playing_since = None;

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

    fn clear_media(&mut self) -> Result<(), EngineError> {
        self.freeze_position();
        self.playing_since = None;
        self.current_media = None;
        self.duration = None;
        self.position = Duration::ZERO;
        self.has_video_track = false;
        self.tracks.clear();
        self.state = PlaybackState::Idle;
        debug!("mock engine cleared media");
        Ok(())
    }

    fn seek(&mut self, position: Duration) -> Result<(), EngineError> {
        if self.current_media.is_none() {
            return Err(EngineError::InvalidState("no media loaded".to_owned()));
        }

        let was_playing = matches!(self.state, PlaybackState::Playing);
        self.freeze_position();
        self.position = self.clamp_position(position);

        if matches!(self.state, PlaybackState::Ended)
            && self.position < self.duration.unwrap_or(Duration::ZERO)
        {
            self.state = PlaybackState::Paused;
        }

        if was_playing && !matches!(self.state, PlaybackState::Ended) {
            self.state = PlaybackState::Playing;
            self.playing_since = Some(Instant::now());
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
        if !(MIN_PLAYBACK_SPEED..=MAX_PLAYBACK_SPEED).contains(&speed) {
            return Err(EngineError::InvalidSpeed(format!(
                "speed {speed} is outside {MIN_PLAYBACK_SPEED}..={MAX_PLAYBACK_SPEED}"
            )));
        }

        if matches!(self.state, PlaybackState::Playing) {
            self.freeze_position();
            self.playing_since = Some(Instant::now());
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
        self.live_position()
    }

    fn get_duration(&self) -> Option<Duration> {
        if self
            .duration_ready
            .as_ref()
            .is_some_and(|ready| !ready.load(std::sync::atomic::Ordering::SeqCst))
        {
            return None;
        }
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

    fn current_media(&self) -> Option<MediaItem> {
        self.current_media.clone()
    }

    fn poll(&mut self) {
        self.maybe_finish_playback();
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
        assert_eq!(engine.get_duration(), Some(DEFAULT_MOCK_DURATION));
        assert_eq!(
            engine.current_media().and_then(|media| media.duration),
            Some(DEFAULT_MOCK_DURATION)
        );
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

    #[test]
    fn should_advance_position_while_playing() {
        let mut engine = MockEngine::new();
        engine
            .load(&MediaSource::from_file("demo.mp3"))
            .expect("load");
        engine.play().expect("play");
        std::thread::sleep(Duration::from_millis(30));
        let position = engine.get_position();
        assert!(position > Duration::ZERO);
        engine.pause().expect("pause");
        let paused_at = engine.get_position();
        assert!(paused_at >= position);
    }
}
