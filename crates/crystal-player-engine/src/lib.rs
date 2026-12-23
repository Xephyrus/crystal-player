//! Media engine abstraction and backends.

pub mod error;
pub mod events;
pub mod mock;
pub mod traits;

pub use error::EngineError;
pub use events::PlayerEvent;
pub use mock::MockEngine;
pub use traits::MediaEngine;
