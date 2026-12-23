//! Media engine abstraction and backends.

pub mod error;
pub mod events;
pub mod factory;
pub mod mock;
pub mod traits;

#[cfg(any(feature = "mpv", test))]
mod state_machine;

#[cfg(feature = "mpv")]
pub mod mpv;

pub use error::EngineError;
pub use events::PlayerEvent;
pub use factory::{DefaultEngine, create_default_engine};
pub use mock::MockEngine;
pub use traits::MediaEngine;

#[cfg(feature = "mpv")]
pub use mpv::MpvEngine;
