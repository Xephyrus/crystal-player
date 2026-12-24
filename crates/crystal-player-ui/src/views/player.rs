//! Player page: cover art / video host region, now-playing chrome, and queue.
//!
//! On Windows with `--features mpv`, a child HWND is positioned over the
//! artwork panel when the engine reports a video track (ADR-002 HWND path).

use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_LG, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4,
    SPACE_6, Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{
    App, ClickEvent, IntoElement, ObjectFit, SharedString, Window, canvas, div, img, prelude::*,
};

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
    let has_video = snapshot.has_video() && !handlers.video_fallback;
    let is_stream = snapshot.is_streaming();
    let stream_url: Option<SharedString> = snapshot.stream_url().map(|url| url.to_owned().into());
    let cover_path = snapshot
        .current_media
        .as_ref()
        .and_then(|media| media.thumbnail.clone());
    let artwork_label: SharedString = if has_video {
        if snapshot.is_playing() {
            "▶ Video".into()
        } else {
            "▣ Video".into()
        }
    } else if is_stream {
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
    let hint: SharedString = if has_video {
        "Video surface via embedded HWND (Windows + mpv) · pause / seek / resize sync with host"
            .into()
    } else if is_stream {
        "http(s) stream via mpv · scrub / resume / queue work like local audio · no HLS chrome yet"
            .into()
    } else if cover_path.is_some() {
        "Cover art from sidecar / embedded tags".into()
    } else if has_media {
        "No cover art found · audio-only".into()
    } else {
        "Load Demo / Open Files, then use Space / ← → / N / P / [ ] / F".into()
    };
    let queue_count = snapshot.queue.len();
    let queue_heading: SharedString = format!("Queue ({queue_count})").into();
    let on_video_bounds = handlers.on_video_bounds.clone();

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
                .child(artwork_panel(
                    theme,
                    cover_path,
                    artwork_label,
                    has_video,
                    on_video_bounds,
                ))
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
                                .when(has_video, |row| {
                                    row.child(
                                        div()
                                            .px(space(SPACE_2))
                                            .py(space(SPACE_1))
                                            .rounded(radius(RADIUS_MD))
                                            .bg(theme.bg_tertiary())
                                            .text_size(font_size(FONT_CAPTION))
                                            .text_color(theme.accent())
                                            .child("Video"),
                                    )
                                })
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
                .child(crate::components::player::queue_list(
                    &snapshot.queue,
                    handlers.on_queue_select,
                )),
        )
}

fn artwork_panel(
    theme: Theme,
    cover_path: Option<std::path::PathBuf>,
    placeholder: SharedString,
    has_video: bool,
    on_bounds: super::BoundsHandler,
) -> impl IntoElement {
    let frame = div()
        .id("player-video-host")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(size_px(280.0))
        .h(size_px(280.0))
        .rounded(radius(RADIUS_LG))
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border())
        .overflow_hidden()
        .child(
            canvas(
                move |bounds, window, cx| {
                    on_bounds(bounds, window, cx);
                },
                |_bounds, (), _window, _cx| {},
            )
            .absolute()
            .size_full(),
        );

    if has_video {
        // Native HWND child paints on top; keep a dark plate underneath.
        return frame
            .bg(gpui::rgb(0x000000))
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_muted())
            .child(placeholder);
    }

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
