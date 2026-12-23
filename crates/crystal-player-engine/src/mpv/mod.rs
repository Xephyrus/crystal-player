//! libmpv-backed media engine (audio-first, feature-gated).

mod backend;
mod handle;
mod worker;

pub use handle::MpvEngine;
