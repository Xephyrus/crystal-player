//! Player page: flexible video stage (aspect contain) + stage transport + queue.

use crate::components::common::{icon_button, loading_overlay, loading_spinner};
use crate::components::icons::IconName;
use crate::components::player::{
    PlaybackControlHandlers, QueueEditHandlers, stage_playback_controls,
};
use crate::i18n;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_LG, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4,
    SPACE_6, Theme, font_size, radius, size_px, space,
};
use crate::views::ClickHandler;
use crystal_player_application::{PlaybackSnapshot, QueueLane};
use crystal_player_common::resolve_demo_cover_path;
use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ObjectFit, SharedString,
    StatefulInteractiveElement, Window, canvas, div, img, prelude::*, relative,
};

use super::ContentHandlers;

/// Renders the Player section for the current playback snapshot.
pub fn player_view<Select, Clear, Fullscreen>(
    snapshot: &PlaybackSnapshot,
    handlers: ContentHandlers<Select, Clear, Fullscreen>,
    transport: &PlaybackControlHandlers,
) -> impl IntoElement
where
    Select: Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    Clear: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Fullscreen: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let theme = Theme::current();
    let title: SharedString = if snapshot.current_media.is_some() {
        snapshot.title().into()
    } else {
        i18n::NO_MEDIA().into()
    };
    let has_media = snapshot.current_media.is_some();
    let has_video = snapshot.has_video() && !handlers.video_fallback;
    let is_stream = snapshot.is_streaming();
    let stream_url: Option<SharedString> = snapshot.stream_url().map(|url| url.to_owned().into());
    let cover_path = snapshot
        .current_media
        .as_ref()
        .and_then(|media| media.thumbnail.clone())
        .filter(|path| path.is_file())
        .or_else(|| {
            if has_video {
                None
            } else {
                resolve_demo_cover_path().filter(|path| path.is_file())
            }
        });
    let is_load_pending = snapshot.is_load_pending;
    let artwork_label: SharedString = if has_video {
        if snapshot.is_playing() {
            i18n::STATE_PLAYING().into()
        } else {
            i18n::BADGE_VIDEO().into()
        }
    } else if is_stream {
        i18n::BADGE_STREAM().into()
    } else if has_media {
        if snapshot.is_playing() {
            i18n::STATE_PLAYING().into()
        } else {
            i18n::READY().into()
        }
    } else {
        i18n::NO_MEDIA().into()
    };
    let queue_count = snapshot.queue.len();
    let lane_label = match snapshot.queue_lane {
        QueueLane::Audio => i18n::QUEUE_LANE_AUDIO(),
        QueueLane::Video => i18n::QUEUE_LANE_VIDEO(),
    };
    let queue_heading: SharedString = format!("{lane_label} ({queue_count})").into();
    let on_video_bounds = handlers.on_video_bounds.clone();
    let on_toggle_play = handlers.on_toggle_play.clone();
    let immersive = handlers.is_fullscreen;

    div()
        .flex()
        .flex_col()
        .size_full()
        .when(!immersive, |root| {
            root.p(space(SPACE_6)).gap(space(SPACE_4)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(space(SPACE_2))
                    .min_w(size_px(0.0))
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
                                .child(i18n::BADGE_VIDEO()),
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
                                .child(i18n::BADGE_STREAM()),
                        )
                    }),
            )
        })
        .when(!immersive, |root| {
            root.children(stream_url.map(|url| {
                div()
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_muted())
                    .child(url)
            }))
        })
        .child(
            div()
                .flex()
                .flex_1()
                .min_h(size_px(200.0))
                .items_stretch()
                .gap(space(SPACE_6))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(size_px(240.0))
                        .when(!immersive, |col| col.gap(space(SPACE_3)))
                        .child(media_stage(
                            MediaStageProps {
                                theme,
                                cover_path,
                                placeholder: artwork_label,
                                has_video,
                                is_load_pending,
                                is_fullscreen: immersive,
                                on_bounds: on_video_bounds,
                                on_toggle: on_toggle_play,
                            },
                            handlers.on_toggle_fullscreen,
                        ))
                        // Immersive FS: stage fills the window; transport is
                        // keyboard + stage click + corner exit control.
                        .when(!immersive, |col| {
                            col.child(stage_playback_controls(snapshot, transport))
                        }),
                )
                .when(!immersive, |row| {
                    row.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space(SPACE_2))
                            .min_h(size_px(0.0))
                            .min_w(size_px(220.0))
                            .max_w(size_px(360.0))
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
                                    .child(page_text_button(
                                        i18n::BTN_CLEAR_QUEUE(),
                                        theme,
                                        handlers.on_clear_queue,
                                    )),
                            )
                            .child(crate::components::player::queue_list(
                                &snapshot.queue,
                                handlers.on_queue_select,
                                QueueEditHandlers {
                                    on_remove: handlers.on_queue_remove.clone(),
                                    on_move: handlers.on_queue_move.clone(),
                                    on_play_next: handlers.on_queue_play_next.clone(),
                                },
                            )),
                    )
                }),
        )
}

struct MediaStageProps {
    theme: Theme,
    cover_path: Option<std::path::PathBuf>,
    placeholder: SharedString,
    has_video: bool,
    is_load_pending: bool,
    is_fullscreen: bool,
    on_bounds: super::BoundsHandler,
    on_toggle: ClickHandler,
}

fn media_stage(
    props: MediaStageProps,
    on_fullscreen: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let MediaStageProps {
        theme,
        cover_path,
        placeholder,
        has_video,
        is_load_pending,
        is_fullscreen,
        on_bounds,
        on_toggle,
    } = props;
    // Outer shell keeps the fullscreen control outside `overflow_hidden` so the
    // rounded clip on the media surface cannot crop the corner button.
    let shell = div()
        .id("player-video-host")
        .relative()
        .flex()
        .flex_1()
        .min_w(size_px(240.0))
        .min_h(size_px(180.0));

    let surface = div()
        .id("player-video-surface")
        .absolute()
        .size_full()
        .rounded(if is_fullscreen {
            radius(0.0)
        } else {
            radius(RADIUS_LG)
        })
        .bg(if has_video {
            gpui::rgb(0x000000)
        } else {
            theme.bg_card()
        })
        .when(!is_fullscreen, |s| {
            s.border_1().border_color(theme.border())
        })
        .overflow_hidden();

    // Near-invisible occluding fill so GPUI hit-tests the full stage even when
    // the HWND video plate sits above the compositor (click-through on the host).
    let toggle_layer = div()
        .id("player-stage-toggle")
        .absolute()
        .top(size_px(0.0))
        .left(size_px(0.0))
        .size_full()
        .bg(gpui::rgba(0x0000_0008))
        .occlude()
        .cursor_pointer()
        .on_click(move |event, window, app| on_toggle(event, window, app));

    let (fs_icon, fs_tip) = if is_fullscreen {
        (IconName::Minimize2, i18n::TIP_EXIT_FULLSCREEN())
    } else {
        (IconName::Maximize, i18n::TIP_FULLSCREEN())
    };

    // Sibling after the toggle layer. Video HWND covers the stage; a region
    // hole in the host exposes this corner so the control stays visible.
    let fullscreen_btn = div()
        .id("player-stage-fullscreen-wrap")
        .absolute()
        .right(space(SPACE_2))
        .bottom(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_secondary())
        .occlude()
        .child(icon_button(
            "player-stage-fullscreen",
            fs_icon,
            fs_tip,
            theme.bg_tertiary(),
            true,
            on_fullscreen,
        ));

    if has_video {
        // Full stage rect — HWND matches it; mpv keepaspect letterboxes inside.
        return shell
            .child(
                surface.child(
                    canvas(
                        move |bounds, window, cx| {
                            on_bounds(bounds, window, cx);
                        },
                        |_bounds, (), _window, _cx| {},
                    )
                    .size_full(),
                ),
            )
            .child(toggle_layer)
            .when(is_load_pending, |stage| stage.child(loading_overlay(theme)))
            .child(fullscreen_btn)
            .into_any_element();
    }

    let cover: AnyElement = if is_load_pending {
        loading_spinner(theme).into_any_element()
    } else {
        match cover_path {
            Some(path) => div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .child(
                    div()
                        .w(size_px(320.0))
                        .h(size_px(320.0))
                        .max_w(relative(0.9))
                        .max_h(relative(0.9))
                        .rounded(radius(RADIUS_LG))
                        .overflow_hidden()
                        .child(
                            img(path)
                                .size_full()
                                .object_fit(ObjectFit::Cover)
                                .rounded(radius(RADIUS_LG)),
                        ),
                )
                .into_any_element(),
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .text_size(font_size(FONT_BODY))
                .text_color(theme.accent())
                .child(placeholder)
                .into_any_element(),
        }
    };

    shell
        .child(surface.child(cover))
        .child(toggle_layer)
        .child(fullscreen_btn)
        .into_any_element()
}

fn page_text_button(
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
        .active(|style| style.opacity(0.75))
        .cursor_pointer()
        .child(label)
        .on_click(on_click)
}
