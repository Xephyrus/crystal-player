//! Player control components.

mod playback_controls;
mod queue_list;

pub use playback_controls::{PlaybackControlHandlers, playback_controls, stage_playback_controls};
pub use queue_list::{QueueEditHandlers, QueueIndexHandler, QueueMoveHandler, queue_list};
