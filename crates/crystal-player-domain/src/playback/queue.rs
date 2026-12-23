//! In-memory playback queue.

use crate::media::MediaItem;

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
}
