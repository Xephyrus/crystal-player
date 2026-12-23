//! Player page: audio artwork placeholder and now-playing chrome.
//!
//! Video embedding remains deferred (ADR-002); this surface is the Phase 3
//! stand-in until a GPUI×libmpv render path is validated.

use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_LG, SPACE_2, SPACE_3, SPACE_4, SPACE_6, Theme,
    font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{IntoElement, SharedString, div, prelude::*};

/// Renders the Player section for the current playback snapshot.
pub fn player_view(snapshot: &PlaybackSnapshot) -> impl IntoElement {
    let theme = Theme;
    let title: SharedString = snapshot.title().into();
    let state: SharedString = snapshot.state_label().into();
    let progress: SharedString = snapshot.progress_label().into();
    let volume: SharedString = format!(
        "Vol {:.0}%{}",
        snapshot.volume * 100.0,
        if snapshot.is_muted { " · muted" } else { "" }
    )
    .into();
    let has_media = snapshot.current_media.is_some();
    let artwork_label: SharedString = if has_media {
        if snapshot.is_playing() {
            "♪ Playing".into()
        } else {
            "♪ Ready".into()
        }
    } else {
        "No media".into()
    };
    let hint: SharedString = if has_media {
        "Audio artwork placeholder · video surface arrives after ADR-002 spike".into()
    } else {
        "Load Demo from the control bar, then use Space / ← → for playback".into()
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .p(space(SPACE_6))
        .gap(space(SPACE_4))
        .child(
            div()
                .text_size(font_size(FONT_BRAND))
                .text_color(theme.text_primary())
                .child("Player"),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(space(SPACE_6))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(size_px(280.0))
                        .h(size_px(280.0))
                        .rounded(radius(RADIUS_LG))
                        .bg(theme.bg_card())
                        .border_1()
                        .border_color(theme.border())
                        .text_size(font_size(FONT_BODY))
                        .text_color(theme.accent())
                        .child(artwork_label),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space(SPACE_2))
                        .min_w(size_px(240.0))
                        .max_w(size_px(420.0))
                        .child(
                            div()
                                .text_size(font_size(FONT_BRAND))
                                .text_color(theme.text_primary())
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_BODY))
                                .text_color(theme.text_secondary())
                                .child(state),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(progress),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(volume),
                        )
                        .child(
                            div()
                                .mt(space(SPACE_3))
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(hint),
                        ),
                ),
        )
}
