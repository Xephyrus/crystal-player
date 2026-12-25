//! Player page: flexible video stage (aspect contain) + stage transport + queue.

use crate::components::common::{TextTooltip, icon_button, loading_overlay, loading_spinner};
use crate::components::icons::IconName;
use crate::components::player::{
    PlaybackControlHandlers, QueueEditHandlers, stage_playback_controls,
};
use crate::i18n;
use crate::platform::OVERLAY_CUTOUT_LOGICAL;
use crate::theme::{
    FONT_BODY, FONT_BRAND, FONT_CAPTION, RADIUS_LG, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4,
    SPACE_6, Theme, font_size, radius, size_px, space,
};
use crate::views::{ClickHandler, SettingsCommandHandler};
use crystal_player_application::{
    MediaTrack, MediaTrackKind, PlaybackCommand, PlaybackSnapshot, QueueLane,
};
use crystal_player_common::{resolve_audio_placeholder_path, resolve_video_placeholder_path};
use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ObjectFit, SharedString,
    StatefulInteractiveElement, Window, canvas, div, img, prelude::*, relative,
};
use std::rc::Rc;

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
    let is_idle_logo = !has_media;
    let is_stream = snapshot.is_streaming();
    let stream_url: Option<SharedString> = snapshot.stream_url().map(|url| url.to_owned().into());
    let cover_path = snapshot
        .current_media
        .as_ref()
        .and_then(|media| media.thumbnail.clone())
        .filter(|path| path.is_file())
        .or_else(|| {
            if snapshot.has_video() || is_idle_logo {
                resolve_video_placeholder_path()
            } else {
                resolve_audio_placeholder_path()
            }
        })
        .filter(|path| path.is_file());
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
    let on_toggle_fullscreen: ClickHandler = Rc::new(handlers.on_toggle_fullscreen);
    let on_settings_command = handlers.on_settings_command.clone();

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
                        .relative()
                        .min_w(size_px(240.0))
                        .when(!immersive, |col| col.gap(space(SPACE_3)))
                        .child(media_stage(MediaStageProps {
                            theme,
                            cover_path,
                            placeholder: artwork_label,
                            has_video,
                            is_load_pending,
                            is_fullscreen: immersive,
                            is_video_settling: handlers.video_settling,
                            is_idle_logo,
                            on_bounds: on_video_bounds,
                            on_toggle: on_toggle_play,
                        }))
                        // Windowed: the transport is part of layout. Immersive:
                        // the strip is an absolute bottom overlay, so it no
                        // longer reserves a permanent dark band; the native
                        // host cutout is enabled only while hover-revealed.
                        .when(!immersive, |col| {
                            let trailing = player_trailing_controls(
                                false,
                                snapshot.has_video(),
                                theme,
                                on_toggle_fullscreen.clone(),
                                on_settings_command.clone(),
                            )
                            .into_any_element();
                            col.child(stage_playback_controls(
                                snapshot,
                                transport,
                                Some(trailing),
                                false,
                            ))
                            .child(track_controls(
                                snapshot,
                                on_settings_command.clone(),
                                handlers.on_add_subtitle_file.clone(),
                                theme,
                            ))
                        })
                        .when(immersive && handlers.immersive_chrome_active, |col| {
                            let trailing = player_trailing_controls(
                                true,
                                snapshot.has_video(),
                                theme,
                                on_toggle_fullscreen.clone(),
                                on_settings_command.clone(),
                            )
                            .into_any_element();
                            let progress = handlers.immersive_chrome_progress.clamp(0.0, 1.0);
                            let content_opacity = ((progress - 0.12) / 0.68).clamp(0.0, 1.0);
                            let offset = OVERLAY_CUTOUT_LOGICAL * (1.0 - progress);
                            col.child(
                                div()
                                    .absolute()
                                    .left(size_px(0.0))
                                    .right(size_px(0.0))
                                    .bottom(size_px(0.0))
                                    .h(size_px(OVERLAY_CUTOUT_LOGICAL))
                                    .overflow_hidden()
                                    .occlude()
                                    .child(
                                        div()
                                            .absolute()
                                            .left(size_px(0.0))
                                            .right(size_px(0.0))
                                            .top(size_px(offset))
                                            .opacity(content_opacity)
                                            .child(stage_playback_controls(
                                                snapshot,
                                                transport,
                                                Some(trailing),
                                                true,
                                            )),
                                    ),
                            )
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

fn track_controls(
    snapshot: &PlaybackSnapshot,
    on_command: SettingsCommandHandler,
    on_add_subtitle: ClickHandler,
    theme: Theme,
) -> impl IntoElement {
    let audio: Vec<&MediaTrack> = snapshot
        .tracks
        .iter()
        .filter(|track| track.kind == MediaTrackKind::Audio)
        .collect();
    let subtitles: Vec<&MediaTrack> = snapshot
        .tracks
        .iter()
        .filter(|track| track.kind == MediaTrackKind::Subtitle)
        .collect();
    let audio_selected = audio
        .iter()
        .position(|track| track.selected)
        .or_else(|| (!audio.is_empty()).then_some(0));
    let audio_label: SharedString = match audio_selected {
        Some(index) => format!(
            "{}: {}",
            i18n::TRACK_AUDIO(),
            track_name(audio[index], index)
        )
        .into(),
        None => i18n::TRACK_AUDIO().into(),
    };
    let audio_next = audio_selected
        .and_then(|index| (audio.len() > 1).then(|| audio[(index + 1) % audio.len()].id));
    let audio_command = on_command.clone();
    let audio_click = move |event: &ClickEvent, window: &mut Window, app: &mut App| {
        if let Some(track_id) = audio_next {
            audio_command(
                PlaybackCommand::SelectAudioTrack(track_id),
                event,
                window,
                app,
            );
        }
    };
    let subtitle_selected = subtitles.iter().position(|track| track.selected);
    let subtitle_label: SharedString = match subtitle_selected {
        Some(index) => format!(
            "{}: {}",
            i18n::TRACK_SUBTITLE(),
            track_name(subtitles[index], index)
        )
        .into(),
        None => i18n::SUBTITLE_OFF().into(),
    };
    let subtitle_next = if subtitles.is_empty() {
        None
    } else {
        match subtitle_selected {
            None => Some(subtitles[0].id),
            Some(index) if index + 1 < subtitles.len() => Some(subtitles[index + 1].id),
            Some(_) => None,
        }
    };
    // A non-empty subtitle list always allows cycling (including back to off).
    let can_cycle_subtitle = !subtitles.is_empty();
    let subtitle_command = on_command.clone();
    let subtitle_click = move |event: &ClickEvent, window: &mut Window, app: &mut App| {
        if can_cycle_subtitle {
            subtitle_command(
                PlaybackCommand::SelectSubtitleTrack(subtitle_next),
                event,
                window,
                app,
            );
        }
    };
    let add_subtitle = move |event: &ClickEvent, window: &mut Window, app: &mut App| {
        on_add_subtitle(event, window, app);
    };

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(space(SPACE_2))
        .when(!audio.is_empty(), |row| {
            row.child(track_button(
                "player-audio-track",
                audio_label,
                i18n::TIP_CYCLE_AUDIO_TRACK(),
                audio_next.is_some(),
                theme,
                audio_click,
            ))
        })
        .when(!subtitles.is_empty(), |row| {
            row.child(track_button(
                "player-subtitle-track",
                subtitle_label,
                i18n::TIP_CYCLE_SUBTITLE_TRACK(),
                can_cycle_subtitle,
                theme,
                subtitle_click,
            ))
        })
        .when(snapshot.current_media.is_some(), |row| {
            row.child(track_button(
                "player-add-subtitle",
                i18n::BTN_ADD_SUBTITLE(),
                i18n::PROMPT_ADD_SUBTITLE(),
                true,
                theme,
                add_subtitle,
            ))
        })
}

fn track_name(track: &MediaTrack, index: usize) -> SharedString {
    let label = track
        .title
        .as_ref()
        .or(track.language.as_ref())
        .filter(|label| !label.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| format!("#{}", index + 1));
    if track.external {
        format!("{label} · ext").into()
    } else {
        label.into()
    }
}

fn track_button(
    id: &'static str,
    label: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    let tooltip = tooltip.into();
    div()
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(theme.bg_tertiary())
        .border_1()
        .border_color(theme.bg_tertiary())
        .text_size(font_size(FONT_CAPTION))
        .text_color(if enabled {
            theme.text_secondary()
        } else {
            theme.text_muted()
        })
        .opacity(if enabled { 1.0 } else { 0.55 })
        .tooltip(move |_, cx| TextTooltip::view(tooltip.clone(), cx))
        .when(enabled, |this| {
            this.focusable()
                .tab_stop(true)
                .focus_visible(|style| style.border_1().border_color(theme.accent()))
                .hover(|style| style.opacity(0.9))
                .active(|style| style.opacity(0.75))
                .cursor_pointer()
                .on_click(on_click)
        })
        .when(!enabled, |this| this.cursor_default())
        .child(label)
        .into_any_element()
}

struct MediaStageProps {
    theme: Theme,
    cover_path: Option<std::path::PathBuf>,
    placeholder: SharedString,
    has_video: bool,
    is_load_pending: bool,
    is_fullscreen: bool,
    is_video_settling: bool,
    is_idle_logo: bool,
    on_bounds: super::BoundsHandler,
    on_toggle: ClickHandler,
}

fn media_stage(props: MediaStageProps) -> AnyElement {
    let MediaStageProps {
        theme,
        cover_path,
        placeholder,
        has_video,
        is_load_pending,
        is_fullscreen,
        is_video_settling,
        is_idle_logo,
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
            .when(is_load_pending || is_video_settling, |stage| {
                stage.child(loading_overlay(theme))
            })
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
                        .w(size_px(if is_idle_logo { 200.0 } else { 320.0 }))
                        .h(size_px(if is_idle_logo { 200.0 } else { 320.0 }))
                        .max_w(relative(0.9))
                        .max_h(relative(0.9))
                        .rounded(radius(RADIUS_LG))
                        .overflow_hidden()
                        .child(
                            img(path)
                                .size_full()
                                .object_fit(if is_idle_logo {
                                    ObjectFit::Contain
                                } else {
                                    ObjectFit::Cover
                                })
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

fn player_trailing_controls(
    immersive: bool,
    can_capture: bool,
    theme: Theme,
    on_fullscreen: ClickHandler,
    on_command: SettingsCommandHandler,
) -> impl IntoElement {
    let (fullscreen_id, fullscreen_icon, fullscreen_tip) = if immersive {
        (
            "player-inline-exit-fullscreen",
            IconName::Minimize2,
            i18n::TIP_EXIT_FULLSCREEN(),
        )
    } else {
        (
            "player-inline-fullscreen",
            IconName::Maximize,
            i18n::TIP_FULLSCREEN(),
        )
    };
    div()
        .flex()
        .items_center()
        .gap(space(SPACE_2))
        .child(icon_button(
            "player-capture-cover",
            IconName::Camera,
            i18n::TIP_CAPTURE_COVER(),
            theme.bg_tertiary(),
            can_capture,
            move |event, window, app| {
                on_command(PlaybackCommand::CaptureFrameAsCover, event, window, app)
            },
        ))
        .child(icon_button(
            fullscreen_id,
            fullscreen_icon,
            fullscreen_tip,
            theme.bg_tertiary(),
            true,
            move |event, window, app| on_fullscreen(event, window, app),
        ))
}
