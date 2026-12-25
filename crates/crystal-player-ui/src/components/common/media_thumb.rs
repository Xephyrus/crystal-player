//! Shared list / queue thumbnail resolution and rendering.

use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::theme::{FONT_CAPTION, RADIUS_MD, Theme, font_size, radius, size_px};
use crystal_player_common::{resolve_audio_placeholder_path, resolve_video_placeholder_path};
use gpui::{AnyElement, IntoElement, ObjectFit, Rgba, SharedString, div, img, prelude::*};
use std::path::{Path, PathBuf};

/// Resolves a list-row cover: prefer on-disk thumbnail, else the optimized
/// transparent PNG placeholder derived from sound.png (audio) or logo.png
/// (video). Streams keep their lightweight type icon.
pub fn resolve_list_thumbnail(
    thumbnail: Option<&Path>,
    is_video: bool,
    is_stream: bool,
) -> Option<PathBuf> {
    if let Some(path) = thumbnail.filter(|path| path.is_file()) {
        return Some(path.to_path_buf());
    }
    if is_stream {
        None
    } else if is_video {
        resolve_video_placeholder_path().filter(|path| path.is_file())
    } else {
        resolve_audio_placeholder_path().filter(|path| path.is_file())
    }
}

/// Description of one list thumbnail / type placeholder.
pub struct ThumbSpec<'a> {
    pub thumbnail: Option<&'a Path>,
    pub size: f32,
    pub is_video: bool,
    pub is_stream: bool,
    /// Queue only: current row shows a play glyph instead of a type/index.
    pub is_current: bool,
    /// Queue only: 1-based index fallback when no artwork is available.
    pub index_label: Option<SharedString>,
    pub border: Rgba,
}

impl Default for ThumbSpec<'_> {
    fn default() -> Self {
        Self {
            thumbnail: None,
            size: 44.0,
            is_video: false,
            is_stream: false,
            is_current: false,
            index_label: None,
            border: gpui::rgba(0x0000_0000),
        }
    }
}

/// Square thumbnail (or type icon) used by library / history / home / queue.
pub fn media_thumb(spec: ThumbSpec<'_>, theme: Theme) -> AnyElement {
    let path = resolve_list_thumbnail(spec.thumbnail, spec.is_video, spec.is_stream);
    let shell = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(size_px(spec.size))
        .h(size_px(spec.size))
        .rounded(radius(RADIUS_MD))
        .overflow_hidden()
        .border_1()
        .border_color(spec.border);

    if let Some(path) = path {
        return shell
            .bg(theme.bg_tertiary())
            .child(img(path).size_full().object_fit(ObjectFit::Cover))
            .into_any_element();
    }

    let placeholder = if spec.is_current {
        icon(IconName::Play, theme.text_primary(), ICON_SIZE - 2.0).into_any_element()
    } else if spec.is_video {
        icon(IconName::Clapperboard, theme.text_muted(), ICON_SIZE - 2.0).into_any_element()
    } else if spec.is_stream {
        icon(IconName::Volume2, theme.text_muted(), ICON_SIZE - 2.0).into_any_element()
    } else if let Some(label) = spec.index_label {
        div()
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_muted())
            .child(label)
            .into_any_element()
    } else {
        icon(IconName::ListMusic, theme.text_muted(), ICON_SIZE - 2.0).into_any_element()
    };

    shell
        .bg(if spec.is_current {
            theme.accent()
        } else {
            theme.bg_tertiary()
        })
        .child(placeholder)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn should_prefer_existing_thumbnail_and_not_use_audio_art_for_video() {
        let dir =
            std::env::temp_dir().join(format!("crystal-player-thumb-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        let existing = dir.join("cover.png");
        fs::write(&existing, b"thumb").expect("write thumb");
        assert_eq!(
            resolve_list_thumbnail(Some(&existing), true, false),
            Some(existing.clone())
        );

        let missing = dir.join("missing.png");
        let video_placeholder = resolve_video_placeholder_path();
        assert_eq!(
            resolve_list_thumbnail(Some(&missing), true, false),
            video_placeholder
        );
        assert_eq!(resolve_list_thumbnail(None, true, false), video_placeholder);
        assert!(resolve_list_thumbnail(None, true, true).is_none());
        if resolve_audio_placeholder_path().is_some() {
            assert_eq!(
                resolve_list_thumbnail(None, false, false),
                resolve_audio_placeholder_path()
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
