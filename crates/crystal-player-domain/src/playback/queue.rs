//! In-memory playback queue.

use crate::media::{MediaItem, MediaSource};
use std::path::Path;

/// Ordered list of media items with a current play index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaybackQueue {
    items: Vec<MediaItem>,
    current: Option<usize>,
}

impl PlaybackQueue {
    /// Creates an empty queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all queued items.
    pub fn items(&self) -> &[MediaItem] {
        &self.items
    }

    /// Updates cover paths for every queue row that points at `path`.
    pub fn set_thumbnail_for_file(&mut self, path: &Path, thumbnail: Option<std::path::PathBuf>) {
        for item in &mut self.items {
            if matches!(&item.source, MediaSource::File(existing) if path_keys_equal(existing, path))
            {
                item.thumbnail = thumbnail.clone();
            }
        }
    }

    /// Returns the number of items in the queue.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the current index, if any.
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    /// Returns the currently selected item, if any.
    pub fn current(&self) -> Option<&MediaItem> {
        self.current.and_then(|index| self.items.get(index))
    }

    /// Clears the queue and selection.
    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
    }

    /// Appends an item and optionally selects it as current.
    pub fn push(&mut self, item: MediaItem, select: bool) -> usize {
        self.items.push(item);
        let index = self.items.len() - 1;
        if select || self.current.is_none() {
            self.current = Some(index);
        }
        index
    }

    /// Replaces an existing row with the same media location, or appends.
    ///
    /// Replaying the same file/URL updates metadata in place instead of
    /// duplicating the queue entry (covers "open again" / library resume).
    /// File paths are compared with a separator/case-insensitive key so
    /// Windows dialog vs DB path variants still match.
    pub fn upsert(&mut self, item: MediaItem, select: bool) -> usize {
        if let Some(index) = self
            .items
            .iter()
            .position(|existing| sources_equivalent(&existing.source, &item.source))
        {
            self.items[index] = item;
            if select || self.current.is_none() {
                self.current = Some(index);
            }
            index
        } else {
            self.push(item, select)
        }
    }

    /// Finds the index of an item with an equivalent source, if any.
    pub fn index_of_source(&self, source: &MediaSource) -> Option<usize> {
        self.items
            .iter()
            .position(|existing| sources_equivalent(&existing.source, source))
    }

    /// Removes the row with an equivalent source, if present.
    ///
    /// Selection stays on the same item where possible: removing a row before
    /// the current one decrements the index, while removing the current row
    /// selects the next row (or the new last row when the removed one was last).
    pub fn remove_by_source(&mut self, source: &MediaSource) -> Option<usize> {
        let index = self.index_of_source(source)?;
        let _ = self.remove(index);
        Some(index)
    }

    /// Removes and returns the row at `index`, keeping the selection valid.
    pub fn remove(&mut self, index: usize) -> Result<MediaItem, QueueError> {
        if index >= self.items.len() {
            return Err(QueueError::OutOfBounds {
                index,
                len: self.items.len(),
            });
        }
        let removed = self.items.remove(index);
        self.current = match self.current {
            Some(current) if current > index => Some(current - 1),
            Some(current) if current == index => {
                if self.items.is_empty() {
                    None
                } else {
                    Some(index.min(self.items.len() - 1))
                }
            }
            current => current,
        };
        Ok(removed)
    }

    /// Moves the row at `from` to `to`, following it with the current selection.
    pub fn move_item(&mut self, from: usize, to: usize) -> Result<(), QueueError> {
        let len = self.items.len();
        if from >= len {
            return Err(QueueError::OutOfBounds { index: from, len });
        }
        if to >= len {
            return Err(QueueError::OutOfBounds { index: to, len });
        }
        if from == to {
            return Ok(());
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        self.current = match self.current {
            Some(current) if current == from => Some(to),
            Some(current) if from < current && current <= to => Some(current - 1),
            Some(current) if to <= current && current < from => Some(current + 1),
            current => current,
        };
        Ok(())
    }

    /// Inserts a row at `index`, shifting a selection at or after that point.
    pub fn insert_at(&mut self, index: usize, item: MediaItem) -> Result<usize, QueueError> {
        let len = self.items.len();
        if index > len {
            return Err(QueueError::OutOfBounds { index, len });
        }
        self.items.insert(index, item);
        if matches!(self.current, Some(current) if index <= current) {
            self.current = self.current.map(|current| current + 1);
        }
        Ok(index)
    }

    /// Selects an existing index as current.
    pub fn select(&mut self, index: usize) -> Result<&MediaItem, QueueError> {
        if index >= self.items.len() {
            return Err(QueueError::OutOfBounds {
                index,
                len: self.items.len(),
            });
        }
        self.current = Some(index);
        Ok(&self.items[index])
    }

    /// Returns whether there is a next item after the current one.
    pub fn has_next(&self) -> bool {
        self.peek_next().is_ok()
    }

    /// Returns whether there is a previous item before the current one.
    pub fn has_previous(&self) -> bool {
        self.peek_previous().is_ok()
    }

    /// Returns the next item without changing the current selection.
    pub fn peek_next(&self) -> Result<&MediaItem, QueueError> {
        let next_index = match self.current {
            Some(index) if index + 1 < self.items.len() => index + 1,
            None if !self.items.is_empty() => 0,
            _ => return Err(QueueError::NoNext),
        };
        Ok(&self.items[next_index])
    }

    /// Returns the previous item without changing the current selection.
    pub fn peek_previous(&self) -> Result<&MediaItem, QueueError> {
        let prev_index = match self.current {
            Some(index) if index > 0 => index - 1,
            _ => return Err(QueueError::NoPrevious),
        };
        Ok(&self.items[prev_index])
    }

    /// Advances to the next item and returns it.
    pub fn select_next(&mut self) -> Result<&MediaItem, QueueError> {
        let next_index = match self.current {
            Some(index) if index + 1 < self.items.len() => index + 1,
            None if !self.items.is_empty() => 0,
            _ => return Err(QueueError::NoNext),
        };
        self.current = Some(next_index);
        Ok(&self.items[next_index])
    }

    /// Moves to the previous item and returns it.
    pub fn select_previous(&mut self) -> Result<&MediaItem, QueueError> {
        let prev_index = match self.current {
            Some(index) if index > 0 => index - 1,
            _ => return Err(QueueError::NoPrevious),
        };
        self.current = Some(prev_index);
        Ok(&self.items[prev_index])
    }
}

/// Whether two sources refer to the same playable location.
fn sources_equivalent(left: &MediaSource, right: &MediaSource) -> bool {
    match (left, right) {
        (MediaSource::File(a), MediaSource::File(b)) => path_keys_equal(a, b),
        (MediaSource::Url(a), MediaSource::Url(b)) => a == b,
        _ => false,
    }
}

fn path_keys_equal(left: &Path, right: &Path) -> bool {
    path_key(left) == path_key(right)
}

fn path_key(path: &Path) -> String {
    let mut key = path.to_string_lossy().replace('\\', "/");
    while key.len() > 1 && key.ends_with('/') {
        key.pop();
    }
    #[cfg(windows)]
    {
        key.make_ascii_lowercase();
    }
    key
}

/// Errors produced while navigating a playback queue.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QueueError {
    /// Requested index is outside the queue.
    #[error("queue index {index} is out of bounds (len {len})")]
    OutOfBounds {
        /// Requested index.
        index: usize,
        /// Queue length.
        len: usize,
    },
    /// There is no next item.
    #[error("no next item in the queue")]
    NoNext,
    /// There is no previous item.
    #[error("no previous item in the queue")]
    NoPrevious,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MediaSource;

    fn item(title: &str) -> MediaItem {
        MediaItem {
            id: title.into(),
            source: MediaSource::from_file(format!("{title}.wav")),
            title: title.to_owned(),
            duration: None,
            thumbnail: None,
        }
    }

    #[test]
    fn should_push_select_and_navigate() {
        let mut queue = PlaybackQueue::new();
        queue.push(item("a"), true);
        queue.push(item("b"), false);
        queue.push(item("c"), false);
        assert_eq!(queue.current().map(|m| m.title.as_str()), Some("a"));
        assert!(queue.has_next());
        assert_eq!(
            queue.peek_next().map(|m| m.title.as_str()),
            Ok("b"),
            "peek must not change selection"
        );
        assert_eq!(queue.current().map(|m| m.title.as_str()), Some("a"));
        queue.select_next().expect("next");
        assert_eq!(queue.current().map(|m| m.title.as_str()), Some("b"));
        queue.select_previous().expect("prev");
        assert_eq!(queue.current().map(|m| m.title.as_str()), Some("a"));
        assert!(!queue.has_previous());
    }

    #[test]
    fn should_upsert_same_source_instead_of_duplicating() {
        let mut queue = PlaybackQueue::new();
        queue.push(item("track"), true);
        queue.push(item("other"), false);
        let mut again = item("track");
        again.title = "Track Updated".into();
        let index = queue.upsert(again, true);
        assert_eq!(index, 0);
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.current_index(), Some(0));
        assert_eq!(queue.items()[0].title, "Track Updated");
    }

    #[test]
    fn should_upsert_file_paths_ignoring_separator_and_case() {
        let mut queue = PlaybackQueue::new();
        queue.push(
            MediaItem {
                id: "a".into(),
                source: MediaSource::from_file(r"F:\Videos\Clip.mp4"),
                title: "Clip".into(),
                duration: None,
                thumbnail: None,
            },
            true,
        );
        let index = queue.upsert(
            MediaItem {
                id: "b".into(),
                source: MediaSource::from_file("f:/videos/clip.mp4"),
                title: "Clip Again".into(),
                duration: None,
                thumbnail: None,
            },
            true,
        );
        assert_eq!(index, 0);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.items()[0].title, "Clip Again");
    }

    #[test]
    fn should_remove_by_source_and_keep_selection_consistent() {
        let mut queue = PlaybackQueue::new();
        queue.push(item("a"), true);
        queue.push(item("b"), false);
        queue.push(item("c"), false);
        queue.select(2).expect("select c");

        let removed = queue.remove_by_source(&MediaSource::from_file("a.wav"));
        assert_eq!(removed, Some(0));
        assert_eq!(
            queue.current().map(|media| media.title.as_str()),
            Some("c"),
            "the same current item stays selected after removing an earlier row"
        );

        // Remove the middle item b; c shifts down but stays selected.
        let removed = queue.remove_by_source(&MediaSource::from_file("b.wav"));
        assert_eq!(removed, Some(0));
        assert_eq!(queue.current().map(|media| media.title.as_str()), Some("c"));

        // Removing the current last item falls back to the new last row.
        queue.push(item("d"), false);
        queue.select(0).expect("select c");
        assert_eq!(
            queue.remove_by_source(&MediaSource::from_file("c.wav")),
            Some(0)
        );
        assert_eq!(queue.current().map(|media| media.title.as_str()), Some("d"));
        assert_eq!(
            queue.remove_by_source(&MediaSource::from_file("missing.wav")),
            None
        );
    }

    #[test]
    fn should_move_and_insert_rows_with_selection_following() {
        let mut queue = PlaybackQueue::new();
        for title in ["a", "b", "c", "d"] {
            queue.push(item(title), false);
        }
        queue.select(1).expect("select b");

        queue.move_item(1, 3).expect("move b to end");
        assert_eq!(
            queue
                .items()
                .iter()
                .map(|media| media.title.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "c", "d", "b"]
        );
        assert_eq!(queue.current().map(|media| media.title.as_str()), Some("b"));

        queue.move_item(3, 0).expect("move b to front");
        assert_eq!(queue.current().map(|media| media.title.as_str()), Some("b"));

        queue.select(2).expect("select c");
        queue
            .move_item(0, 2)
            .expect("move before-current row after c");
        assert_eq!(
            queue.current().map(|media| media.title.as_str()),
            Some("c"),
            "current row stays selected while its index shifts"
        );
        let current_before = queue.current_index().expect("current");
        queue.insert_at(1, item("e")).expect("insert e");
        assert_eq!(
            queue.current_index(),
            Some(current_before + 1),
            "insert before the current row shifts the selection"
        );
        assert_eq!(queue.current().map(|media| media.title.as_str()), Some("c"));

        assert!(matches!(
            queue.move_item(99, 0),
            Err(QueueError::OutOfBounds { index: 99, .. })
        ));
        assert!(matches!(
            queue.remove(queue.len()),
            Err(QueueError::OutOfBounds { .. })
        ));
    }
}
