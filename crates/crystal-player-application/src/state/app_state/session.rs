//! Session queue persistence and restore for AppState (both audio/video lanes).

use super::*;

impl AppState {
    pub(super) fn restore_session_queue(&mut self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        let session = match io.load_session_and_wait() {
            Ok(session) => session,
            Err(error) => {
                warn!(%error, "failed to restore session queue");
                return;
            }
        };
        if session.entries.is_empty() {
            return;
        }
        let desired_current = session.current_index;
        let original_len = session.entries.len();
        let mut restored_current: Option<(QueueLane, usize)> = None;
        let mut kept = 0usize;
        self.queue.clear();
        self.stashed_queue.clear();
        self.active_lane = QueueLane::Audio;
        for (original_index, entry) in session.entries.into_iter().enumerate() {
            let SessionQueueEntry {
                source,
                title,
                lane: saved_lane,
            } = entry;
            let mut item = match source {
                MediaSource::File(path) => {
                    let path = absolute_library_path(&path);
                    if !path.is_file() {
                        warn!(
                            path = %path.display(),
                            "skipping missing local file from session queue"
                        );
                        continue;
                    }
                    MediaItem::from_file_path(path)
                }
                MediaSource::Url(url) => MediaItem::from_url(url),
            };
            item.title = title;
            // New snapshots record the engine-confirmed lane explicitly. Legacy
            // rows have no lane and fall back to extension classification.
            let lane = match saved_lane {
                Some(SessionQueueLane::Audio) => QueueLane::Audio,
                Some(SessionQueueLane::Video) => QueueLane::Video,
                None => Self::lane_for_source(&item.source),
            };
            let new_index = self.push_on_lane(lane, item, false);
            kept += 1;
            if desired_current == Some(original_index) {
                restored_current = Some((lane, new_index));
            }
        }
        if let Some((lane, index)) = restored_current {
            self.activate_lane(lane);
            let _ = self.queue.select(index);
        } else if !self.queue.items().is_empty() {
            let _ = self.queue.select(0);
        } else if !self.stashed_queue.items().is_empty() {
            self.activate_lane(QueueLane::Video);
            let _ = self.queue.select(0);
        }
        // Persist when missing files were dropped or path-key upserts collapsed
        // older duplicate rows left from before separator/case-insensitive keys.
        let unique = self.queue.len() + self.stashed_queue.len();
        if kept != original_len || unique != original_len {
            self.persist_session_queue_async();
        }
        // Do not auto-play on launch.
    }

    pub(super) fn poll_library_changes(&mut self) {
        let dirty = self
            .library_io
            .as_ref()
            .is_some_and(LibraryIoQueue::take_cache_dirty);
        if dirty {
            // Coalesced async refresh: replacing cache_reload_rx drops older
            // responses, so a previously requested snapshot can never overwrite
            // the newer history/library state (including progress writes).
            self.reload_library_cache_async();
        }
    }

    pub(super) fn persist_session_queue_async(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        io.enqueue_session(self.session_queue_snapshot());
    }

    pub(super) fn persist_session_queue_sync(&self) {
        let Some(io) = self.library_io.as_ref() else {
            return;
        };
        io.write_session_and_wait(self.session_queue_snapshot());
    }

    pub(super) fn session_queue_snapshot(&self) -> SessionQueue {
        let mut entries: Vec<SessionQueueEntry> =
            Vec::with_capacity(self.queue.len() + self.stashed_queue.len());
        let mut current_index = None;
        // Active lane first, then the inactive lane. Keep current_index pointing
        // at the active queue's selection in the flattened list; each entry also
        // records its lane so an engine-detected video in an unusual container
        // is restored to the video lane instead of being reclassified by suffix.
        for (index, item) in self.queue.items().iter().enumerate() {
            if self.queue.current_index() == Some(index) {
                current_index = Some(entries.len());
            }
            entries.push(SessionQueueEntry {
                source: item.source.clone(),
                title: item.title.clone(),
                lane: Some(session_lane(self.active_lane)),
            });
        }
        let stashed_lane = match self.active_lane {
            QueueLane::Audio => QueueLane::Video,
            QueueLane::Video => QueueLane::Audio,
        };
        entries.extend(
            self.stashed_queue
                .items()
                .iter()
                .map(|item| SessionQueueEntry {
                    source: item.source.clone(),
                    title: item.title.clone(),
                    lane: Some(session_lane(stashed_lane)),
                }),
        );
        SessionQueue {
            entries,
            current_index,
        }
    }
}

fn session_lane(lane: QueueLane) -> SessionQueueLane {
    match lane {
        QueueLane::Audio => SessionQueueLane::Audio,
        QueueLane::Video => SessionQueueLane::Video,
    }
}
