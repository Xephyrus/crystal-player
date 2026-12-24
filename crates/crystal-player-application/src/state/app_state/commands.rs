//! Playback command dispatch for [`AppState`].

use super::*;

impl AppState {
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
                if matches!(error, PlaybackCommandError::Library(_)) {
                    self.library_message = Some(error.to_string());
                }
                Err(error)
            }
        }
    }

    /// Executes a playback command against the engine / queue.
    pub fn execute_playback(
        &mut self,
        command: PlaybackCommand,
    ) -> Result<(), PlaybackCommandError> {
        if self.pending_load.is_some()
            && !matches!(
                command,
                PlaybackCommand::CancelLoad | PlaybackCommand::SetVideoTarget(_)
            )
        {
            return Err(
                EngineError::InvalidState("a media load is still in progress".into()).into(),
            );
        }
        match command {
            PlaybackCommand::Play => self.engine.play()?,
            PlaybackCommand::Pause => {
                self.engine.pause()?;
                self.persist_current_progress_brief();
            }
            PlaybackCommand::CancelLoad => {
                self.cancel_pending_load();
            }
            PlaybackCommand::Stop => {
                self.persist_current_progress_brief();
                self.engine.stop()?;
            }
            PlaybackCommand::TogglePlayPause => {
                if self.engine.get_state().is_playing() {
                    self.engine.pause()?;
                    self.persist_current_progress_brief();
                } else if self.engine.current_media().is_some() {
                    self.engine.play()?;
                } else if let Some(item) = self.queue.current().cloned() {
                    self.begin_media_load(item, PendingLoadAction::PlayCurrent { autoplay: true })?;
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
                let path = absolute_library_path(&resolve_demo_media_path().ok_or_else(|| {
                    EngineError::LoadFailed(
                        "demo media not found (expected resources/demo/sample.wav under the workspace)"
                            .into(),
                    )
                })?);
                // Cover art is resolved off the UI thread by the shell after load.
                let item = MediaItem::from_file_path(path.clone());
                // Prefer an existing queue row for the same demo path so repeated
                // Load Demo clicks do not flood the session queue.
                if let Some(index) = self.queue.items().iter().position(|queued| {
                    matches!(
                        &queued.source,
                        MediaSource::File(existing)
                            if absolute_library_path(existing) == path
                    )
                }) {
                    let previous_index = self.queue.current_index();
                    self.auto_advanced_from = None;
                    self.begin_media_load(
                        item,
                        PendingLoadAction::LoadDemo {
                            existing_index: Some(index),
                            previous_index,
                        },
                    )?;
                } else {
                    self.begin_media_load(
                        item,
                        PendingLoadAction::LoadDemo {
                            existing_index: None,
                            previous_index: None,
                        },
                    )?;
                }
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
                self.begin_media_load(
                    item,
                    PendingLoadAction::PlayQueueIndex {
                        index,
                        previous_index: previous,
                    },
                )?;
            }
            PlaybackCommand::ClearQueue => {
                self.queue.clear();
                self.auto_advanced_from = None;
                self.persist_session_queue_async();
            }
            PlaybackCommand::OpenPaths(paths) => {
                self.open_paths(paths)?;
            }
            PlaybackCommand::OpenUrl(url) => {
                self.open_url(url)?;
            }
            PlaybackCommand::ScanLibrary(scope) => {
                self.start_library_scan(scope)?;
            }
            PlaybackCommand::PlayLibraryItem(id) => {
                self.play_library_item(id)?;
            }
            PlaybackCommand::PlayHistoryItem(id) => {
                self.play_history_item(id)?;
            }
            PlaybackCommand::ToggleFavorite(id) => {
                self.toggle_favorite(id)?;
            }
            PlaybackCommand::SetVideoTarget(target) => {
                self.engine.set_video_target(target)?;
            }
        }

        Ok(())
    }
}
