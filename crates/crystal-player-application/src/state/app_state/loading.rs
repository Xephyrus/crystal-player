//! Async media-load state machine: pending item + post-load continuation.

use super::*;
use std::collections::VecDeque;

/// Type of media loaded by an in-flight `pending_load`.
pub(super) enum PendingLoadAction {
    LoadDemo {
        existing_index: Option<usize>,
        previous_index: Option<usize>,
    },
    PlayQueueIndex {
        index: usize,
        previous_index: Option<usize>,
    },
    PlayAdjacent {
        forward: bool,
    },
    PlayCurrent {
        autoplay: bool,
    },
    PlayLibraryItem,
    PlayHistoryItem,
    OpenUrl,
    AutoAdvance {
        wrap: bool,
    },
    OpenPaths {
        current_path: PathBuf,
        remaining: VecDeque<PathBuf>,
        accepted: Vec<PathBuf>,
        skipped: usize,
        last_error: Option<PlaybackCommandError>,
    },
}

pub(super) struct PendingLoad {
    item: MediaItem,
    action: PendingLoadAction,
    cancelled: bool,
}

impl AppState {
    /// Best-effort cancellation of an in-flight async media load (CancelLoad / shutdown).
    pub fn cancel_pending_load(&mut self) {
        if self.pending_load.is_some() {
            if let Some(pending) = self.pending_load.as_mut() {
                pending.cancelled = true;
            }
            self.engine.cancel_load();
        }
    }

    /// Polls the engine for a completed async load and runs or discards its action.
    pub(super) fn poll_pending_load(&mut self) {
        if self.pending_load.is_none() {
            return;
        }
        let Some(result) = self.engine.poll_load() else {
            return;
        };
        let Some(pending) = self.pending_load.take() else {
            return;
        };
        if pending.cancelled {
            // Honor cancel for Ok and Err alike — never run the post-load action.
            // Ok means FileLoaded raced ahead of cancel: unload so the engine
            // does not keep media the queue never accepted.
            self.status_message = Some(crate::status_messages::load_canceled(self.settings.locale));
            self.status_is_error = false;
            if result.is_ok() {
                let _ = self.engine.clear_media();
            }
            self.sync_sticky_media_with_engine();
        } else if let Some(missing_path) = match &pending.item.source {
            MediaSource::File(path) if result.is_err() && !path.exists() => Some(path.clone()),
            _ => None,
        } {
            // The file vanished between the initial existence check and the
            // asynchronous decoder open. Clean the library/history rows just
            // like the synchronous missing-file path.
            self.remove_missing_media(&missing_path);
            self.sync_sticky_media_with_engine();
            let error: PlaybackCommandError =
                LibraryError::MissingFile(missing_path.clone()).into();
            let message = crate::status_messages::user_error(self.settings.locale, &error);
            self.status_message = Some(message.clone());
            self.status_is_error = true;
            self.library_message = Some(message);
        } else if let Err(error) = self.finish_pending_load(pending, result) {
            let message = crate::status_messages::user_error(self.settings.locale, &error);
            self.status_message = Some(message.clone());
            self.status_is_error = true;
            if matches!(error, PlaybackCommandError::Library(_)) {
                self.library_message = Some(message);
            }
        }
    }

    /// Starts a non-blocking media load and schedules the post-load action.
    ///
    /// Synchronous backends (Mock/default and any backend without pending work)
    /// finish inside this call, preserving old immediate-state behavior. MPV
    /// returns with a pending worker reply that `poll_engine` drains later.
    pub(super) fn begin_media_load(
        &mut self,
        item: MediaItem,
        action: PendingLoadAction,
    ) -> Result<(), PlaybackCommandError> {
        if self.pending_load.is_some() {
            return Err(
                EngineError::InvalidState("a media load is already in progress".into()).into(),
            );
        }
        // Brief wait so next/prev / OpenPaths are less likely to lose the prior
        // track's position on a process kill (same policy as pause/stop).
        self.persist_current_progress_brief();
        self.pending_stream_resume = None;
        let source = item.source.clone();
        self.pending_load = Some(PendingLoad {
            item,
            action,
            cancelled: false,
        });
        match self.engine.begin_load(&source) {
            Ok(()) => {
                if self.engine.has_pending_load() {
                    Ok(())
                } else if let Some(pending) = self.pending_load.take() {
                    self.finish_pending_load(pending, Ok(()))
                } else {
                    Ok(())
                }
            }
            Err(error) => {
                if let Some(pending) = self.pending_load.take() {
                    self.finish_pending_load(pending, Err(error))
                } else {
                    Err(error.into())
                }
            }
        }
    }

    fn finish_pending_load(
        &mut self,
        pending: PendingLoad,
        result: Result<(), EngineError>,
    ) -> Result<(), PlaybackCommandError> {
        match result {
            Ok(()) => self.finish_loaded_media(pending),
            Err(error) => self.fail_pending_load(pending.action, error.into()),
        }
    }

    fn finish_loaded_media(&mut self, pending: PendingLoad) -> Result<(), PlaybackCommandError> {
        let PendingLoad { item, action, .. } = pending;
        self.playing_item = Some(item.clone());
        // Autosave cooldown / position are per-source; reset so the new track
        // is not gated by the previous item's wall-clock or Duration value.
        self.last_progress_autosave = None;
        self.last_autosaved_position = None;
        self.apply_saved_resume_position();

        // Keep navigation-within-queue on the current lane; new media switches
        // to the audio or video playlist so shuffle never crosses kinds.
        let stays_on_lane = matches!(
            action,
            PendingLoadAction::PlayQueueIndex { .. }
                | PendingLoadAction::PlayAdjacent { .. }
                | PendingLoadAction::AutoAdvance { .. }
                | PendingLoadAction::PlayCurrent { .. }
        );
        let engine_lane = self.lane_for_engine();
        let loaded_lane = match &action {
            // Demo is defined as audio media (its queue row is looked up on
            // that lane before loading), so it must not depend on a transient
            // engine video flag.
            PendingLoadAction::LoadDemo { .. } => Self::lane_for_source(&item.source),
            _ => engine_lane,
        };
        if !stays_on_lane {
            self.activate_lane(loaded_lane);
        } else if engine_lane != self.active_lane {
            // Unusual containers may be queued on the audio lane by extension
            // classification and only discovered as video by the engine. Make
            // the engine-confirmed lane win: move (not duplicate) the loaded row
            // and select it there before running the continuation.
            let should_play = match &action {
                PendingLoadAction::PlayCurrent { autoplay } => *autoplay,
                _ => true,
            };
            let should_open_player = matches!(&action, PendingLoadAction::PlayQueueIndex { .. });
            self.place_loaded_item_on_lane(item, engine_lane);
            self.auto_advanced_from = None;
            if should_play {
                self.engine.play()?;
            }
            self.persist_session_queue_async();
            if should_open_player {
                self.navigate_to(NavigationSection::Player);
            }
            return Ok(());
        }

        match action {
            PendingLoadAction::LoadDemo {
                existing_index,
                previous_index,
            } => {
                if let Some(index) = existing_index {
                    if let Err(error) = self.queue.select(index) {
                        if let Some(previous) = previous_index {
                            let _ = self.queue.select(previous);
                        }
                        return Err(error.into());
                    }
                    self.engine.play()?;
                } else {
                    self.place_loaded_item_on_lane(item, loaded_lane);
                }
                self.auto_advanced_from = None;
                self.persist_session_queue_async();
                self.navigate_to(NavigationSection::Player);
            }
            PendingLoadAction::PlayQueueIndex {
                index,
                previous_index,
            } => {
                if let Err(error) = self.queue.select(index) {
                    if let Some(previous) = previous_index {
                        let _ = self.queue.select(previous);
                    }
                    return Err(error.into());
                }
                self.auto_advanced_from = None;
                self.engine.play()?;
                self.persist_session_queue_async();
                self.navigate_to(NavigationSection::Player);
            }
            PendingLoadAction::PlayAdjacent { forward } => {
                if forward {
                    let _ = self.queue.select_next();
                } else {
                    let _ = self.queue.select_previous();
                }
                self.engine.play()?;
                self.persist_session_queue_async();
            }
            PendingLoadAction::PlayCurrent { autoplay } => {
                if autoplay {
                    self.engine.play()?;
                }
            }
            PendingLoadAction::PlayLibraryItem | PendingLoadAction::PlayHistoryItem => {
                self.place_loaded_item_on_lane(item, loaded_lane);
                self.auto_advanced_from = None;
                self.engine.play()?;
                self.persist_session_queue_async();
                self.navigate_to(NavigationSection::Player);
            }
            PendingLoadAction::OpenUrl => {
                self.place_loaded_item_on_lane(item, loaded_lane);
                self.auto_advanced_from = None;
                self.engine.play()?;
                self.persist_session_queue_async();
                self.library_message =
                    Some(crate::status_messages::stream_opened(self.settings.locale));
                self.navigate_to(NavigationSection::Player);
            }
            PendingLoadAction::AutoAdvance { wrap } => {
                if wrap {
                    let _ = self.queue.select(0);
                } else {
                    let _ = self.queue.select_next();
                }
                if let Err(error) = self.engine.play() {
                    self.status_message = Some(crate::status_messages::user_error(
                        self.settings.locale,
                        &PlaybackCommandError::Engine(error),
                    ));
                    self.status_is_error = true;
                }
                self.persist_session_queue_async();
            }
            PendingLoadAction::OpenPaths {
                current_path,
                remaining,
                mut accepted,
                skipped,
                last_error,
            } => {
                self.place_loaded_item_on_lane(item, loaded_lane);
                self.auto_advanced_from = None;
                accepted.push(current_path);
                for path in remaining {
                    let lane = Self::lane_for_source(&MediaSource::File(path.clone()));
                    self.push_on_lane(lane, MediaItem::from_file_path(path.clone()), false);
                    accepted.push(path);
                }
                self.engine.play()?;
                self.persist_session_queue_async();
                if let Some(io) = self.library_io.as_ref() {
                    io.enqueue_upsert_paths(accepted);
                }
                if skipped > 0 {
                    self.library_message = Some(crate::status_messages::open_paths_skipped(
                        self.settings.locale,
                        skipped,
                        last_error.as_ref(),
                    ));
                }
                self.navigate_to(NavigationSection::Player);
            }
        }
        Ok(())
    }

    fn fail_pending_load(
        &mut self,
        action: PendingLoadAction,
        error: PlaybackCommandError,
    ) -> Result<(), PlaybackCommandError> {
        match action {
            PendingLoadAction::OpenPaths {
                current_path: _,
                mut remaining,
                accepted,
                mut skipped,
                last_error: _,
            } => {
                skipped += 1;
                if let Some(next_path) = remaining.pop_front() {
                    let item = MediaItem::from_file_path(next_path.clone());
                    return self.begin_media_load(
                        item,
                        PendingLoadAction::OpenPaths {
                            current_path: next_path,
                            remaining,
                            accepted,
                            skipped,
                            last_error: Some(error),
                        },
                    );
                }
                // Exhausted candidates: drop sticky overlay if the engine no
                // longer owns media (mpv clears on failed loadfile).
                self.sync_sticky_media_with_engine();
                Err(error)
            }
            PendingLoadAction::OpenUrl => {
                self.sync_sticky_media_with_engine();
                let detail = crate::status_messages::user_error(self.settings.locale, &error);
                self.library_message = Some(crate::status_messages::stream_failed(
                    self.settings.locale,
                    detail,
                ));
                Err(error)
            }
            _ => {
                self.sync_sticky_media_with_engine();
                Err(error)
            }
        }
    }

    /// Drops `playing_item` when the engine no longer owns matching media so
    /// snapshots / queue highlights cannot claim a source that was unloaded.
    fn sync_sticky_media_with_engine(&mut self) {
        match self.engine.current_media() {
            None => {
                self.playing_item = None;
                self.pending_stream_resume = None;
            }
            Some(media) => {
                if self
                    .playing_item
                    .as_ref()
                    .is_some_and(|playing| !sources_match(&playing.source, &media.source))
                {
                    self.playing_item = None;
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn sync_sticky_media_with_engine_for_test(&mut self) {
        self.sync_sticky_media_with_engine();
    }
}
