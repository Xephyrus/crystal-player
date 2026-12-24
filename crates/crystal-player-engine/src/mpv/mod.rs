//! libmpv-backed media engine (Windows video embed via `wid`, feature-gated).

mod backend;
mod handle;
mod worker;

pub use handle::MpvEngine;
