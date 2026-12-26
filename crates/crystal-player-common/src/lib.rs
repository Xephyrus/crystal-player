//! Shared constants and utilities for Crystal Player.
//!
//! Keep this crate free of domain or UI business logic.

pub mod constants;
pub mod library_path;
pub mod media_extensions;
pub mod paths;
pub mod platform_dirs;

pub use constants::*;
pub use library_path::{
    absolute_library_path, is_filesystem_root, is_under_library_root, normalize_library_path,
    normalize_library_path_str,
};
pub use media_extensions::{
    has_audio_extension, has_openable_media_extension, has_video_extension, is_non_media_extension,
};
pub use paths::{
    resolve_audio_placeholder_path, resolve_brand_logo_path, resolve_demo_cover_path,
    resolve_demo_media_fallback_path, resolve_demo_media_path, resolve_video_placeholder_path,
};
pub use platform_dirs::{app_data_dir, default_music_dir};
