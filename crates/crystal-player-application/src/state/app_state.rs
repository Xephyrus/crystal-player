//! Root application state.

use crystal_player_common::{cycle_playback_speed, resolve_demo_media_path};
use crystal_player_domain::{MediaItem, MediaSource, PlaybackQueue, PlaybackState, QueueError};
use crystal_player_engine::{EngineError, MediaEngine, create_default_engine};
use crystal_player_infrastructure::resolve_cover_path;
use std::path::Path;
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
    /// Cover retained for the engine's current media (survives ClearQueue).
    playing_thumbnail: Option<std::path::PathBuf>,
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
            playing_thumbnail: None,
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
    ///
    /// May auto-advance the queue when the current track has ended.
    pub fn playback_snapshot(&mut self) -> PlaybackSnapshot {
        self.poll_engine();
        self.maybe_auto_advance();
        self.snapshot_from_engine()
    }

    /// Returns the engine duration without running queue auto-advance.
    ///
    /// Used by interactive seek so a click on the progress bar cannot
    /// unexpectedly skip to the next track while state is `Ended`.
    pub fn engine_duration(&mut self) -> Option<Duration> {
        self.poll_engine();
        self.engine.get_duration()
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
            PlaybackCommand::Stop => {
                self.engine.stop()?;
                self.playing_thumbnail = None;
            }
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
                let target = relative_seek_target(current, self.engine.get_duration(), delta_secs);
                self.engine.seek(target)?;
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
            PlaybackCommand::SetSpeed(speed) => self.engine.set_speed(speed)?,
            PlaybackCommand::CycleSpeedForward => {
                let next = cycle_playback_speed(self.engine.get_speed(), true);
                self.engine.set_speed(next)?;
            }
            PlaybackCommand::CycleSpeedBackward => {
                let next = cycle_playback_speed(self.engine.get_speed(), false);
                self.engine.set_speed(next)?;
            }
            PlaybackCommand::LoadDemo => {
                let path = resolve_demo_media_path().ok_or_else(|| {
                    EngineError::LoadFailed(
                        "demo media not found (expected resources/demo/sample.wav under the workspace)"
                            .into(),
                    )
                })?;
                let item = media_item_with_cover(path);
                // Load first so a failed load does not leave the queue pointing
                // at an item that is not playing.
                self.load_media(&item)?;
                self.queue.push(item, true);
                self.auto_advanced_from = None;
                self.navigate_to(NavigationSection::Player);
            }
            PlaybackCommand::PlayNext => {
                self.play_adjacent(true)?;
            }
            PlaybackCommand::PlayPrevious => {
                self.play_adjacent(false)?;
            }
            PlaybackCommand::PlayQueueIndex(index) => {
                let previous = self.queue.current_index();
                let item =
                    self.queue
                        .items()
                        .get(index)
                        .cloned()
                        .ok_or(QueueError::OutOfBounds {
                            index,
                            len: self.queue.len(),
                        })?;
                self.auto_advanced_from = None;
                self.load_media(&item)?;
                if let Err(error) = self.queue.select(index) {
                    if let Some(prev) = previous {
                        let _ = self.queue.select(prev);
                    }
                    return Err(error.into());
                }
                self.engine.play()?;
                self.navigate_to(NavigationSection::Player);
            }
            PlaybackCommand::ClearQueue => {
                self.queue.clear();
                self.auto_advanced_from = None;
            }
        }

        Ok(())
    }

    fn poll_engine(&mut self) {
        self.engine.poll();
        if let Some(error) = self.engine.take_runtime_error() {
            self.status_message = Some(error);
        }
    }

    fn snapshot_from_engine(&self) -> PlaybackSnapshot {
        PlaybackSnapshot {
            state: self.engine.get_state(),
            current_media: self.current_media_with_cover(),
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

    fn load_media(&mut self, item: &MediaItem) -> Result<(), PlaybackCommandError> {
        self.engine.load(&item.source)?;
        self.playing_thumbnail = item.thumbnail.clone();
        Ok(())
    }

    fn load_and_play(
        &mut self,
        item: &MediaItem,
        autoplay: bool,
    ) -> Result<(), PlaybackCommandError> {
        self.load_media(item)?;
        if autoplay {
            self.engine.play()?;
        }
        Ok(())
    }

    fn play_adjacent(&mut self, forward: bool) -> Result<(), PlaybackCommandError> {
        let item = if forward {
            self.queue.peek_next()?.clone()
        } else {
            self.queue.peek_previous()?.clone()
        };
        self.auto_advanced_from = None;
        // Load first so a failure leaves the queue selection unchanged.
        self.load_media(&item)?;
        if forward {
            let _ = self.queue.select_next();
        } else {
            let _ = self.queue.select_previous();
        }
        self.engine.play()?;
        Ok(())
    }

    /// Engine snapshots omit cover paths; overlay queue / sticky playing cover.
    fn current_media_with_cover(&self) -> Option<MediaItem> {
        let mut media = self.engine.current_media()?;
        if media.thumbnail.is_none() {
            if let Some(queued) = self.queue.current() {
                if queued.thumbnail.is_some() && sources_match(&media.source, &queued.source) {
                    media.thumbnail = queued.thumbnail.clone();
                }
            }
        }
        if media.thumbnail.is_none() {
            media.thumbnail = self.playing_thumbnail.clone();
        }
        Some(media)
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
        let Ok(item) = self.queue.peek_next().cloned() else {
            return;
        };

        // Remember the attempt so a failing next track does not spin forever.
        self.auto_advanced_from = Some(index);
        match self.load_media(&item) {
            Ok(()) => {
                let _ = self.queue.select_next();
                if let Err(error) = self.engine.play() {
                    self.status_message = Some(error.to_string());
                }
            }
            Err(error) => {
                self.status_message = Some(error.to_string());
            }
        }
    }
}

fn media_item_with_cover(path: impl AsRef<Path>) -> MediaItem {
    let path = path.as_ref();
    let mut item = MediaItem::from_file_path(path);
    item.thumbnail = resolve_cover_path(path);
    item
}

fn sources_match(left: &MediaSource, right: &MediaSource) -> bool {
    match (left, right) {
        (MediaSource::File(a), MediaSource::File(b)) => a == b,
        (MediaSource::Url(a), MediaSource::Url(b)) => a == b,
        _ => false,
    }
}

/// Computes an absolute seek target for a relative seek, clamped only when the
/// media duration is known (streams often report no duration at all).
fn relative_seek_target(
    current: Duration,
    duration: Option<Duration>,
    delta_secs: i64,
) -> Duration {
    let offset = Duration::from_secs(delta_secs.unsigned_abs());
    let target = if delta_secs >= 0 {
        current.saturating_add(offset)
    } else {
        current.saturating_sub(offset)
    };
    duration.map_or(target, |duration| target.min(duration))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crystal_player_domain::PlaybackState;
    use crystal_player_engine::{EngineError, MediaEngine, MockEngine};
    use std::time::Duration;

    fn test_state() -> AppState {
        AppState::with_engine(Box::new(MockEngine::new()))
    }

    /// Test double whose `load` always fails; other methods delegate to Mock.
    struct FailingLoadEngine {
        inner: MockEngine,
    }

    impl FailingLoadEngine {
        fn always_fail() -> Self {
            Self {
                inner: MockEngine::new(),
            }
        }
    }

    impl MediaEngine for FailingLoadEngine {
        fn load(&mut self, _source: &MediaSource) -> Result<(), EngineError> {
            Err(EngineError::LoadFailed("forced load failure".into()))
        }

        fn play(&mut self) -> Result<(), EngineError> {
            self.inner.play()
        }

        fn pause(&mut self) -> Result<(), EngineError> {
            self.inner.pause()
        }

        fn stop(&mut self) -> Result<(), EngineError> {
            self.inner.stop()
        }

        fn seek(&mut self, position: Duration) -> Result<(), EngineError> {
            self.inner.seek(position)
        }

        fn set_volume(&mut self, volume: f32) -> Result<(), EngineError> {
            self.inner.set_volume(volume)
        }

        fn set_speed(&mut self, speed: f64) -> Result<(), EngineError> {
            self.inner.set_speed(speed)
        }

        fn set_muted(&mut self, muted: bool) -> Result<(), EngineError> {
            self.inner.set_muted(muted)
        }

        fn get_position(&self) -> Duration {
            self.inner.get_position()
        }

        fn get_duration(&self) -> Option<Duration> {
            self.inner.get_duration()
        }

        fn get_state(&self) -> PlaybackState {
            self.inner.get_state()
        }

        fn get_volume(&self) -> f32 {
            self.inner.get_volume()
        }

        fn get_speed(&self) -> f64 {
            self.inner.get_speed()
        }

        fn is_muted(&self) -> bool {
            self.inner.is_muted()
        }

        fn current_media(&self) -> Option<MediaItem> {
            self.inner.current_media()
        }

        fn poll(&mut self) {
            self.inner.poll();
        }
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
        assert!(
            snapshot
                .current_media
                .as_ref()
                .and_then(|media| media.thumbnail.as_ref())
                .is_some(),
            "demo sidecar cover.png should resolve as thumbnail"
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
        assert!(
            snapshot
                .current_media
                .as_ref()
                .and_then(|media| media.thumbnail.as_ref())
                .is_some(),
            "clearing the queue should keep the playing cover"
        );
    }

    #[test]
    fn should_auto_advance_only_after_successful_load() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");
        // PlayQueueIndex already load+plays.
        state
            .execute_playback(PlaybackCommand::PlayQueueIndex(0))
            .expect("select first");
        assert!(state.playback_snapshot().is_playing());

        let duration = state.engine_duration().expect("duration");
        state
            .execute_playback(PlaybackCommand::Seek(duration))
            .expect("seek to end while playing");
        state.poll_engine();
        assert_eq!(state.engine.get_state(), PlaybackState::Ended);
        assert_eq!(state.queue.current_index(), Some(0));

        let snapshot = state.playback_snapshot();
        assert!(
            snapshot.queue[1].is_current,
            "auto-advance should commit the next queue index after load"
        );
        assert!(snapshot.is_playing());
    }

    #[test]
    fn should_not_mutate_queue_when_reading_engine_duration() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo again");
        state
            .execute_playback(PlaybackCommand::PlayQueueIndex(0))
            .expect("select first");
        assert!(state.playback_snapshot().is_playing());

        let duration = state.engine_duration().expect("duration");
        state
            .execute_playback(PlaybackCommand::Seek(duration))
            .expect("seek end");
        state.poll_engine();
        assert_eq!(state.engine.get_state(), PlaybackState::Ended);
        assert_eq!(state.queue.current_index(), Some(0));

        let _ = state.engine_duration();
        assert_eq!(
            state.queue.current_index(),
            Some(0),
            "engine_duration must not auto-advance the queue"
        );
    }

    #[test]
    fn should_keep_queue_index_when_adjacent_load_fails() {
        let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
        let path = resolve_demo_media_path().expect("demo path");
        state.queue.push(media_item_with_cover(&path), true);
        state.queue.push(media_item_with_cover(&path), false);
        assert_eq!(state.queue.current_index(), Some(0));

        let error = state
            .dispatch_playback(PlaybackCommand::PlayNext)
            .expect_err("next load should fail");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));
        assert_eq!(
            state.queue.current_index(),
            Some(0),
            "failed PlayNext must not advance the queue"
        );
    }

    #[test]
    fn should_cycle_and_set_playback_speed() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");

        state
            .execute_playback(PlaybackCommand::CycleSpeedForward)
            .expect("cycle forward");
        assert!((state.playback_snapshot().speed - 1.25).abs() < f64::EPSILON);

        state
            .execute_playback(PlaybackCommand::CycleSpeedBackward)
            .expect("cycle backward");
        assert!((state.playback_snapshot().speed - 1.0).abs() < f64::EPSILON);

        state
            .execute_playback(PlaybackCommand::SetSpeed(1.5))
            .expect("set speed");
        assert!((state.playback_snapshot().speed - 1.5).abs() < f64::EPSILON);

        let error = state
            .dispatch_playback(PlaybackCommand::SetSpeed(8.0))
            .expect_err("reject invalid speed");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));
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

    #[test]
    fn should_seek_forward_when_duration_is_unknown() {
        assert_eq!(
            relative_seek_target(Duration::from_secs(30), None, 10),
            Duration::from_secs(40)
        );
        assert_eq!(
            relative_seek_target(Duration::from_secs(5), None, -10),
            Duration::ZERO
        );
    }

    #[test]
    fn should_clamp_relative_seek_when_duration_is_known() {
        assert_eq!(
            relative_seek_target(Duration::from_secs(170), Some(Duration::from_secs(180)), 10),
            Duration::from_secs(180)
        );
        assert_eq!(
            relative_seek_target(
                Duration::from_secs(170),
                Some(Duration::from_secs(180)),
                -10
            ),
            Duration::from_secs(160)
        );
    }

    #[test]
    fn should_handle_extreme_relative_seek_deltas() {
        let current = Duration::from_secs(30);
        assert_eq!(
            relative_seek_target(current, None, i64::MIN),
            Duration::ZERO
        );
        assert_eq!(
            relative_seek_target(current, None, i64::MAX),
            Duration::from_secs(30 + i64::MAX as u64)
        );
    }

    #[test]
    fn should_not_enqueue_demo_when_load_fails() {
        let mut state = AppState::with_engine(Box::new(FailingLoadEngine::always_fail()));
        let error = state
            .dispatch_playback(PlaybackCommand::LoadDemo)
            .expect_err("load demo should fail");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));

        let snapshot = state.playback_snapshot();
        assert!(snapshot.queue.is_empty());
        assert!(snapshot.current_media.is_none());
        assert_eq!(state.current_section(), NavigationSection::Home);
    }

    #[test]
    fn should_keep_existing_queue_when_demo_load_fails() {
        let mut state = test_state();
        state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect("load demo");
        let queue_len = state.queue.len();
        let current_index = state.queue.current_index();

        state.engine = Box::new(FailingLoadEngine::always_fail());
        let error = state
            .execute_playback(PlaybackCommand::LoadDemo)
            .expect_err("load demo should fail");
        assert!(matches!(error, PlaybackCommandError::Engine(_)));
        assert_eq!(state.queue.len(), queue_len);
        assert_eq!(state.queue.current_index(), current_index);
    }
}
