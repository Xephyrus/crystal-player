//! Player page: cover art / artwork placeholder, now-playing chrome, and queue.
//!
//! Video embedding remains deferred (ADR-002); this surface is the Phase 3
//! stand-in until a GPUI×libmpv render path is validated.

use crate::components::player::queue_list;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_LG, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4,
    SPACE_6, Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{App, ClickEvent, IntoElement, ObjectFit, SharedString, Window, div, img, prelude::*};

use super::ContentHandlers;

/// Renders the Player section for the current playback snapshot.
pub fn player_view<Select, Clear, Fullscreen>(
    snapshot: &PlaybackSnapshot,
    handlers: ContentHandlers<Select, Clear, Fullscreen>,
) -> impl IntoElement
where
    Select: Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    Clear: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Fullscreen: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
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
    let speed: SharedString = format!("Speed {:.2}x", snapshot.speed).into();
    let has_media = snapshot.current_media.is_some();
    let is_stream = snapshot.is_streaming();
    let stream_url: Option<SharedString> = snapshot.stream_url().map(|url| url.to_owned().into());
    let cover_path = snapshot
        .current_media
        .as_ref()
        .and_then(|media| media.thumbnail.clone());
    let artwork_label: SharedString = if is_stream {
        if snapshot.is_playing() {
            "◎ Streaming".into()
        } else {
            "◎ Stream".into()
        }
    } else if has_media {
        if snapshot.is_playing() {
            "♪ Playing".into()
        } else {
            "♪ Ready".into()
        }
    } else {
        "No media".into()
    };
    let hint: SharedString = if is_stream {
        "http(s) stream via mpv · scrub / resume / queue work like local audio · no HLS chrome yet"
            .into()
    } else if cover_path.is_some() {
        "Cover art from sidecar / embedded tags · video surface arrives after ADR-002 spike".into()
    } else if has_media {
        "No cover art found · video surface arrives after ADR-002 spike".into()
    } else {
        "Load Demo from the control bar, then use Space / ← → / N / P / [ ] / F".into()
    };
    let queue_count = snapshot.queue.len();
    let queue_heading: SharedString = format!("Queue ({queue_count})").into();

    div()
        .flex()
        .flex_col()
        .size_full()
        .p(space(SPACE_6))
        .gap(space(SPACE_4))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(font_size(FONT_BRAND))
                        .text_color(theme.text_primary())
                        .child("Player"),
                )
                .child(page_button(
                    "Fullscreen",
                    theme,
                    handlers.on_toggle_fullscreen,
                )),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(space(SPACE_6))
                .child(artwork_panel(theme, cover_path, artwork_label))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space(SPACE_2))
                        .min_w(size_px(240.0))
                        .max_w(size_px(420.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(space(SPACE_2))
                                .child(
                                    div()
                                        .text_size(font_size(FONT_BRAND))
                                        .text_color(theme.text_primary())
                                        .child(title),
                                )
                                .when(is_stream, |row| {
                                    row.child(
                                        div()
                                            .px(space(SPACE_2))
                                            .py(space(SPACE_1))
                                            .rounded(radius(RADIUS_MD))
                                            .bg(theme.bg_tertiary())
                                            .text_size(font_size(FONT_CAPTION))
                                            .text_color(theme.accent())
                                            .child("Stream"),
                                    )
                                }),
                        )
                        .children(stream_url.map(|url| {
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(url)
                        }))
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
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(speed),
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
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_2))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(font_size(FONT_BODY))
                                .text_color(theme.text_secondary())
                                .child(queue_heading),
                        )
                        .child(page_button("Clear Queue", theme, handlers.on_clear_queue)),
                )
                .child(queue_list(&snapshot.queue, handlers.on_queue_select)),
        )
}

fn artwork_panel(
    theme: Theme,
    cover_path: Option<std::path::PathBuf>,
    placeholder: SharedString,
) -> impl IntoElement {
    let frame = div()
        .flex()
        .items_center()
        .justify_center()
        .w(size_px(280.0))
        .h(size_px(280.0))
        .rounded(radius(RADIUS_LG))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border())
        .overflow_hidden();

    match cover_path {
        Some(path) => frame.child(
            img(path)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(radius(RADIUS_LG)),
        ),
        None => frame
            .text_size(font_size(FONT_BODY))
            .text_color(theme.accent())
            .child(placeholder),
    }
}

fn page_button(
    label: impl Into<SharedString>,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(SharedString::from(format!("page-btn-{label}")))
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .text_size(font_size(FONT_CAPTION))
        .text_color(theme.text_primary())
        .hover(|style| style.opacity(0.9))
        .cursor_pointer()
        .child(label)
        .on_click(on_click)
}
