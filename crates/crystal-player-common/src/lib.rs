//! Shared constants and utilities for Crystal Player.
//!
//! Keep this crate free of domain or UI business logic.

pub mod constants;
pub mod paths;

pub use constants::*;
pub use paths::{
    resolve_audio_placeholder_path, resolve_brand_logo_path, resolve_demo_cover_path,
    resolve_demo_media_fallback_path, resolve_demo_media_path, resolve_video_placeholder_path,
};
