//! Playback command dispatch for [`AppState`].

use super::*;

impl AppState {
    /// Executes a playback command and records a status message on failure.
    pub fn dispatch_playback(
        &mut self,
        command: PlaybackCommand,
    ) -> Result<(), PlaybackCommandError> {
        // Commands may set a success status (for example "added to queue").
        // Drop stale messages first, then let a successful command keep any
        // status it wrote instead of unconditionally clearing it again.
        self.status_message = None;
        self.status_is_error = false;
        match self.execute_playback(command) {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = crate::status_messages::user_error(self.settings.locale, &error);
                self.status_message = Some(message.clone());
                self.status_is_error = true;
                if matches!(error, PlaybackCommandError::Library(_)) {
                    self.library_message = Some(message);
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
                PlaybackCommand::CancelLoad
                    | PlaybackCommand::SetVideoTarget(_)
                    | PlaybackCommand::SetLocale(_)
                    | PlaybackCommand::SetAppearance(_)
                    | PlaybackCommand::SetAdvanceMode(_)
                    | PlaybackCommand::CancelLibraryScan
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
                self.pending_stream_resume = None;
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
                // User seek wins over a deferred stream resume that is still
                // waiting for duration — otherwise the later resume seek would
                // clobber this position when duration finally arrives.
                self.pending_stream_resume = None;
                self.engine.seek(position)?;
            }
            PlaybackCommand::SeekBy(delta_secs) => {
                if self.engine.current_media().is_none() {
                    return Err(PlaybackCommandError::NoMedia);
                }
                self.auto_advanced_from = None;
                self.pending_stream_resume = None;
                let current = self.engine.get_position();
                let target = relative_seek_target(current, self.engine.get_duration(), delta_secs);
                self.engine.seek(target)?;
            }
            PlaybackCommand::SetVolume(volume) => {
                self.engine.set_volume(volume)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::AdjustVolume(delta) => {
                let next = (self.engine.get_volume() + delta).clamp(0.0, 1.0);
                self.engine.set_volume(next)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::SetMuted(muted) => {
                self.engine.set_muted(muted)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::ToggleMute => {
                let muted = self.engine.is_muted();
                self.engine.set_muted(!muted)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::SetSpeed(speed) => {
                self.engine.set_speed(speed)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::CycleSpeedForward => {
                let next = cycle_playback_speed(self.engine.get_speed(), true);
                self.engine.set_speed(next)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::CycleSpeedBackward => {
                let next = cycle_playback_speed(self.engine.get_speed(), false);
                self.engine.set_speed(next)?;
                self.remember_playback_preferences();
            }
            PlaybackCommand::LoadDemo => {
                let url = validate_http_url(DEMO_MEDIA_URL)?;
                // Prefer the branded audio cover over any demo-folder sidecar.
                let mut item = MediaItem::from_url(url);
                item.thumbnail = resolve_demo_cover_path();
                // Demo audio lives on the audio playlist. Look up its existing
                // row on that lane without switching until the load succeeds, so
                // a failed/canceled load leaves the current lane and selection
                // untouched.
                let lane = Self::lane_for_source(&item.source);
                let (existing_index, previous_index) = if self.active_lane == lane {
                    (
                        self.queue.index_of_source(&item.source),
                        self.queue.current_index(),
                    )
                } else {
                    (
                        self.stashed_queue.index_of_source(&item.source),
                        self.stashed_queue.current_index(),
                    )
                };
                self.auto_advanced_from = None;
                self.begin_media_load(
                    item,
                    PendingLoadAction::LoadDemo {
                        existing_index,
                        previous_index,
                    },
                )?;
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
            PlaybackCommand::RemoveQueueIndex(index) => {
                let _ = self.queue.remove(index)?;
                self.auto_advanced_from = None;
                self.persist_session_queue_async();
            }
            PlaybackCommand::MoveQueueIndex { from, to } => {
                if from != to {
                    self.queue.move_item(from, to)?;
                    self.auto_advanced_from = None;
                    self.persist_session_queue_async();
                }
            }
            PlaybackCommand::PlayQueueIndexNext(index) => {
                if let Some(current) = self.queue.current_index() {
                    if index != current {
                        let target = if index < current {
                            current
                        } else {
                            current + 1
                        };
                        self.queue.move_item(index, target)?;
                        self.auto_advanced_from = None;
                        self.persist_session_queue_async();
                    }
                }
            }
            PlaybackCommand::QueueLibraryItem { id, play_next } => {
                self.queue_library_item(id, play_next)?;
            }
            PlaybackCommand::QueueHistoryItem { id, play_next } => {
                self.queue_history_item(id, play_next)?;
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
            PlaybackCommand::CancelLibraryScan => {
                self.cancel_library_scan();
            }
            PlaybackCommand::PlayLibraryItem(id) => {
                self.play_library_item(id)?;
            }
            PlaybackCommand::PlayHistoryItem(id) => {
                self.play_history_item(id)?;
            }
            PlaybackCommand::DeleteHistoryItem(id) => {
                self.delete_history_item(id)?;
            }
            PlaybackCommand::ClearHistory => {
                self.clear_history()?;
            }
            PlaybackCommand::ToggleFavorite(id) => {
                self.toggle_favorite(id)?;
            }
            PlaybackCommand::RemoveLibraryItem(id) => {
                self.remove_library_item(id)?;
            }
            PlaybackCommand::SetVideoTarget(target) => {
                self.engine.set_video_target(target)?;
            }
            PlaybackCommand::SelectAudioTrack(track_id) => {
                self.engine.select_audio_track(track_id)?;
            }
            PlaybackCommand::SelectSubtitleTrack(track_id) => {
                self.engine.select_subtitle_track(track_id)?;
            }
            PlaybackCommand::AddSubtitleFile(path) => {
                self.engine.add_subtitle_file(&path)?;
            }
            PlaybackCommand::CaptureFrameAsCover => {
                self.capture_current_frame_cover()?;
            }
            PlaybackCommand::SelectQueueLane(lane) => {
                self.activate_lane(lane);
                self.persist_session_queue_async();
            }
            PlaybackCommand::SetLocale(locale) => {
                let changed = self.settings.locale != locale;
                self.settings.locale = locale;
                if changed {
                    // Transient status copy is stored as a formatted string in the
                    // language that produced it; drop it instead of mixing locales.
                    self.library_message = None;
                }
                self.persist_settings()?;
            }
            PlaybackCommand::SetAppearance(appearance) => {
                self.settings.appearance = appearance;
                self.persist_settings()?;
            }
            PlaybackCommand::SetAdvanceMode(mode) => {
                self.settings.advance_mode = mode;
                self.persist_settings()?;
            }
        }

        Ok(())
    }
}
