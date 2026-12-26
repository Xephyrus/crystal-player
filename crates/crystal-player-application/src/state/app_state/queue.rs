//! Queue lanes, views, auto-advance, and display-title helpers for AppState.

use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

impl AppState {
    pub(super) fn queue_views(&self) -> Vec<QueueEntryView> {
        let current = self.queue.current_index();
        let items = self.queue.items();
        let name_counts = count_file_names(items.iter().map(|item| &item.source));
        let thumbnails = self.library_thumbnail_lookup();
        let is_video_lane = self.active_lane == QueueLane::Video;
        // `is_current` means the engine-owned source when media is loaded.
        // Before playback (restored session) or after a failed/cancelled load
        // it denotes the still-selected queue row, which Play will reload.
        let engine_media = self.engine.current_media();
        let playing = engine_media.as_ref().or(self.playing_item.as_ref());
        items
            .iter()
            .enumerate()
            .map(|(index, item)| QueueEntryView {
                index,
                title: display_title_for_source(&item.source, &item.title, &name_counts),
                is_current: match playing {
                    Some(playing) => sources_match(&playing.source, &item.source),
                    None => current == Some(index),
                },
                // The lane is authoritative: a file row reaches the video lane
                // only through an extension match or an engine-confirmed video
                // track, including unusual containers not in the suffix list.
                // Streams keep their dedicated stream badge/icon instead.
                is_video: is_video_lane && matches!(&item.source, MediaSource::File(_)),
                is_stream: matches!(item.source, MediaSource::Url(_)),
                thumbnail: item.thumbnail.clone().or_else(|| match &item.source {
                    MediaSource::File(path) => thumbnails
                        .get(&normalize_library_path(path))
                        .cloned()
                        .flatten(),
                    MediaSource::Url(_) => None,
                }),
            })
            .collect()
    }

    /// Queue that Next/Prev / transport adjacency should follow.
    pub(super) fn queue_for_playback(&self) -> &PlaybackQueue {
        if self.engine.current_media().is_some() && self.lane_for_engine() != self.active_lane {
            &self.stashed_queue
        } else {
            &self.queue
        }
    }

    pub(super) fn maybe_auto_advance(&mut self) {
        if self.pending_load.is_some() {
            return;
        }
        if self.engine.get_state() != PlaybackState::Ended {
            return;
        }
        // Advance the playing lane even if the UI is browsing the other tab,
        // but only after confirming there really is a destination. Switching
        // first made Manual-at-EOF / last-item-at-Auto bounce the user back to
        // the playing lane on every snapshot with no navigation to show for it.
        let playback_lane = self.lane_for_engine();
        let (index, item, wrap) = {
            let playback_queue = self.queue_for_playback();
            let Some(index) = playback_queue.current_index() else {
                return;
            };
            if self.auto_advanced_from == Some(index) {
                return;
            }
            let (item, wrap) = match self.settings.advance_mode {
                PlaybackAdvanceMode::Manual => return,
                PlaybackAdvanceMode::Auto => match playback_queue.peek_next().cloned() {
                    Ok(item) => (item, false),
                    Err(_) => return,
                },
                PlaybackAdvanceMode::Shuffle => {
                    let Some(item) = shuffle_next_item(playback_queue, index) else {
                        return;
                    };
                    (item, false)
                }
                PlaybackAdvanceMode::Loop => match playback_queue.peek_next().cloned() {
                    Ok(item) => (item, false),
                    Err(_) => match playback_queue.items().first().cloned() {
                        Some(item) => (item, true),
                        None => return,
                    },
                },
            };
            (index, item, wrap)
        };
        let previous_lane = self.active_lane;
        let switched_lane =
            self.engine.current_media().is_some() && playback_lane != self.active_lane;
        if switched_lane {
            self.activate_lane(playback_lane);
        }
        // Remember the attempt so a failing next track does not spin forever.
        self.auto_advanced_from = Some(index);
        if let Err(error) = self.begin_media_load(item, PendingLoadAction::AutoAdvance { wrap }) {
            if switched_lane && self.pending_load.is_none() {
                self.activate_lane(previous_lane);
            }
            self.status_message = Some(crate::status_messages::user_error(
                self.settings.locale,
                &error,
            ));
            self.status_is_error = true;
        }
    }

    /// Returns the active playlist lane (audio vs video).
    pub fn active_lane(&self) -> QueueLane {
        self.active_lane
    }

    /// Number of rows in either queue lane, whether active or stashed.
    pub(super) fn lane_len(&self, lane: QueueLane) -> usize {
        if lane == self.active_lane {
            self.queue.len()
        } else {
            self.stashed_queue.len()
        }
    }

    /// Swaps the active and stashed playlists when the media kind changes.
    pub(super) fn activate_lane(&mut self, lane: QueueLane) {
        if self.active_lane == lane {
            return;
        }
        std::mem::swap(&mut self.queue, &mut self.stashed_queue);
        self.active_lane = lane;
        self.auto_advanced_from = None;
    }

    /// Classifies a source into the audio or video playlist lane by extension.
    pub(super) fn lane_for_source(source: &MediaSource) -> QueueLane {
        match source {
            MediaSource::File(path) if has_video_extension(path) => QueueLane::Video,
            _ => QueueLane::Audio,
        }
    }

    /// Lane implied by the engine after a successful load.
    pub(super) fn lane_for_engine(&self) -> QueueLane {
        if self.engine.has_video_track() {
            QueueLane::Video
        } else {
            QueueLane::Audio
        }
    }

    /// Upserts onto the matching lane; switches lane when `select` is true.
    ///
    /// Same [`MediaSource`] replaces the prior row so replaying a file does not
    /// grow duplicate queue entries. A copy on the other lane is removed first
    /// so a source never remains duplicated across audio and video lanes.
    pub(super) fn push_on_lane(&mut self, lane: QueueLane, item: MediaItem, select: bool) -> usize {
        if select {
            self.activate_lane(lane);
            self.stashed_queue.remove_by_source(&item.source);
            self.queue.upsert(item, true)
        } else if self.active_lane == lane {
            self.stashed_queue.remove_by_source(&item.source);
            self.queue.upsert(item, false)
        } else {
            self.queue.remove_by_source(&item.source);
            self.stashed_queue.upsert(item, false)
        }
    }

    /// Places a successfully loaded item on its engine-confirmed lane.
    ///
    /// This handles unusual containers whose suffix classification put a row on
    /// the audio lane even though the engine found a video track: the loaded row
    /// is moved (not duplicated) to the video lane and selected.
    pub(super) fn place_loaded_item_on_lane(&mut self, item: MediaItem, lane: QueueLane) -> usize {
        self.push_on_lane(lane, item, true)
    }

    /// Inserts `item` immediately after the current row in the active lane.
    ///
    /// An existing equivalent row is moved instead of duplicated. If the item is
    /// already the current row this is a no-op; an empty queue selects the row.
    pub(super) fn insert_after_current(&mut self, item: MediaItem) -> Result<(), QueueError> {
        let is_current = self
            .queue
            .current()
            .is_some_and(|current| sources_match(&current.source, &item.source));
        if is_current {
            return Ok(());
        }
        self.queue.remove_by_source(&item.source);
        self.stashed_queue.remove_by_source(&item.source);
        let index = self
            .queue
            .current_index()
            .map(|current| current + 1)
            .unwrap_or(0);
        self.queue.insert_at(index, item)?;
        if self.queue.current_index().is_none() {
            let _ = self.queue.select(index);
        }
        Ok(())
    }
}

pub(super) fn shuffle_next_item(queue: &PlaybackQueue, current: usize) -> Option<MediaItem> {
    let len = queue.len();
    if len <= 1 {
        return None;
    }
    // `Instant::now().elapsed()` is effectively zero; use wall-clock entropy
    // so Shuffle mode actually varies the next queue item.
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let next = shuffled_next_index(len, current, seed);
    queue.items().get(next).cloned()
}

pub(super) fn shuffled_next_index(len: usize, current: usize, seed: u128) -> usize {
    let offset = (seed as usize % (len - 1)) + 1;
    (current + offset) % len
}

pub(super) fn count_file_names<'a>(
    sources: impl Iterator<Item = &'a MediaSource>,
) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for source in sources {
        if let Some(name) = file_name_with_ext(source) {
            *counts.entry(name).or_insert(0) += 1;
        }
    }
    counts
}

pub(super) fn file_name_with_ext(source: &MediaSource) -> Option<String> {
    match source {
        MediaSource::File(path) => path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned),
        MediaSource::Url(_) => None,
    }
}

pub(super) fn display_title_for_source(
    source: &MediaSource,
    fallback_title: &str,
    name_counts: &HashMap<String, usize>,
) -> String {
    match source {
        MediaSource::File(path) => {
            let Some(name) = file_name_with_ext(source) else {
                return fallback_title.to_owned();
            };
            if name_counts.get(&name).copied().unwrap_or(0) > 1 {
                let parent = path
                    .parent()
                    .and_then(|parent| parent.file_name())
                    .and_then(|name| name.to_str())
                    .unwrap_or("…");
                format!("{name} · {parent}")
            } else {
                name
            }
        }
        MediaSource::Url(_) => fallback_title.to_owned(),
    }
}
