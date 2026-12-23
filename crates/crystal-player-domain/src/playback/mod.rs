//! Playback domain models.

mod queue;
mod state;

pub use queue::{PlaybackQueue, QueueError};
pub use state::PlaybackState;
