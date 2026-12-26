//! Player page: flexible video stage (aspect contain) + stage transport + queue.

use crate::components::common::{TextTooltip, icon_button, loading_overlay, loading_spinner};
use crate::components::icons::IconName;
use crate::components::player::{
    PlaybackControlHandlers, QueueEditHandlers, stage_playback_controls,
};
use crate::i18n;
use crate::platform::{OVERLAY_CUTOUT_LOGICAL, immersive_chrome_strip_offset};
use crate::theme::{
    COVER_ART, COVER_IDLE, FONT_BODY, FONT_BRAND, FONT_CAPTION, PLAYER_TITLE_ROW_H,
    QUEUE_PANEL_MAX_W, RADIUS_LG, RADIUS_MD, SIDEBAR_WIDTH, SPACE_1, SPACE_2, SPACE_3, SPACE_4,
    SPACE_6, STAGE_MIN_H, STAGE_MIN_W, TRACK_CONTROLS_H, Theme, VIDEO_HOST_MIN_H, font_size,
    radius, size_px, space,
};
use crate::views::{ClickHandler, PlayerStageHandlers, QueueHandlers, SettingsCommandHandler};
use crystal_player_application::{
    MediaTrack, MediaTrackKind, PlaybackCommand, PlaybackSnapshot, QueueLane,
};
use crystal_player_common::{resolve_audio_placeholder_path, resolve_video_placeholder_path};
use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ObjectFit, SharedString,
    StatefulInteractiveElement, Window, canvas, div, img, prelude::*, relative,
};

/// Renders the Player section for the current playback snapshot.
pub fn player_view(
    snapshot: &PlaybackSnapshot,
    queue: QueueHandlers,
    stage: PlayerStageHandlers,
    transport: &PlaybackControlHandlers,
) -> impl IntoElement {
    let theme = Theme::current();
    let is_load_pending = snapshot.is_load_pending;
    let title: SharedString = if is_load_pending {
        i18n::STATE_LOADING_ELLIPSIS().into()
    } else if snapshot.current_media.is_some() {
        snapshot.title().into()
    } else {
        i18n::NO_MEDIA().into()
    };
    let has_media = snapshot.current_media.is_some();
    let has_video = snapshot.has_video() && !stage.video_fallback;
    // Keep the stage in the loading chrome during A/V switches — do not flash
    // the idle logo / 「暂无媒体」 while a load is still in flight.
    let is_idle_logo = !has_media && !is_load_pending;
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
    let artwork_label: SharedString = if is_load_pending {
        i18n::STATE_LOADING_ELLIPSIS().into()
    } else if has_video {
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
    let on_video_bounds = stage.on_video_bounds.clone();
    let on_toggle_play = stage.on_toggle_play.clone();
    let immersive = stage.is_fullscreen;
    let on_toggle_fullscreen = stage.on_toggle_fullscreen.clone();
    let on_settings_command = stage.on_settings_command.clone();
    let on_add_subtitle_file = stage.on_add_subtitle_file.clone();
    let video_settling = stage.video_settling;
    let immersive_chrome_active = stage.immersive_chrome_active;
    let immersive_chrome_progress = stage.immersive_chrome_progress;
    let on_clear_queue = queue.on_clear_queue.clone();
    let on_queue_select = queue.on_queue_select.clone();
    let queue_edit = QueueEditHandlers {
        on_remove: queue.on_queue_remove,
        on_move: queue.on_queue_move,
        on_play_next: queue.on_queue_play_next,
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .when(!immersive, |root| {
            root.p(space(SPACE_6)).gap(space(SPACE_4)).child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(space(SPACE_2))
                    .w_full()
                    .h(size_px(PLAYER_TITLE_ROW_H))
                    .min_w(size_px(0.0))
                    .child(
                        div()
                            .id("player-page-title")
                            .flex_1()
                            .min_w(size_px(0.0))
                            .text_size(font_size(FONT_BRAND))
                            .text_color(theme.text_primary())
                            .truncate()
                            .child(title),
                    )
                    .when(has_video, |row| {
                        row.child(
                            div()
                                .flex_shrink_0()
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
                                .flex_shrink_0()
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
                .min_h(size_px(STAGE_MIN_H))
                .items_stretch()
                .gap(space(SPACE_6))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .relative()
                        .min_w(size_px(STAGE_MIN_W))
                        .when(!immersive, |col| col.gap(space(SPACE_3)))
                        .child(media_stage(MediaStageProps {
                            theme,
                            cover_path,
                            placeholder: artwork_label,
                            has_video,
                            is_load_pending,
                            is_fullscreen: immersive,
                            is_video_settling: video_settling,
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
                            // flex_none + fixed track row: sibling chrome must not
                            // steal height from the flex_1 stage on A/V switches.
                            col.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .w_full()
                                    .gap(space(SPACE_3))
                                    .child(stage_playback_controls(
                                        snapshot,
                                        transport,
                                        Some(trailing),
                                        false,
                                    ))
                                    .child(track_controls(
                                        snapshot,
                                        on_settings_command.clone(),
                                        on_add_subtitle_file.clone(),
                                        theme,
                                    )),
                            )
                        })
                        .when(immersive && immersive_chrome_active, |col| {
                            let trailing = player_trailing_controls(
                                true,
                                snapshot.has_video(),
                                theme,
                                on_toggle_fullscreen.clone(),
                                on_settings_command.clone(),
                            )
                            .into_any_element();
                            let progress = immersive_chrome_progress.clamp(0.0, 1.0);
                            let content_opacity = ((progress - 0.12) / 0.68).clamp(0.0, 1.0);
                            let offset = immersive_chrome_strip_offset(progress);
                            // Audio has no HWND letterbox behind the strip — use
                            // the same solid stage chrome as windowed mode so the
                            // bar stays readable over cover art. Video keeps the
                            // transparent strip (cutout reveals dark letterbox).
                            let audio_scrim = !has_video;
                            // Outer band is layout-only (no occlude) so stage
                            // play/pause stays clickable while the strip fades.
                            // Occlude only the visible control strip.
                            col.child(
                                div()
                                    .absolute()
                                    .left(size_px(0.0))
                                    .right(size_px(0.0))
                                    .bottom(size_px(0.0))
                                    .h(size_px(OVERLAY_CUTOUT_LOGICAL))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .absolute()
                                            .left(size_px(0.0))
                                            .right(size_px(0.0))
                                            .top(size_px(offset))
                                            .opacity(content_opacity)
                                            .when(content_opacity > 0.01, |strip| {
                                                strip.occlude().when(audio_scrim, |s| {
                                                    s.bg(theme.bg_secondary())
                                                        .border_t_1()
                                                        .border_color(theme.border())
                                                })
                                            })
                                            .child(stage_playback_controls(
                                                snapshot,
                                                transport,
                                                Some(trailing),
                                                // Audio uses solid wrapper scrim above;
                                                // keep immersive=true for layout/id only.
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
                            .min_w(size_px(SIDEBAR_WIDTH))
                            .max_w(size_px(QUEUE_PANEL_MAX_W))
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
                                        move |event, window, app| {
                                            on_clear_queue(event, window, app)
                                        },
                                    )),
                            )
                            .child(crate::components::player::queue_list(
                                &snapshot.queue,
                                on_queue_select,
                                queue_edit,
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

    // Fixed single-row height: chips may appear/disappear when switching
    // audio↔video or while tracks load, but must not reflow the flex stage.
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(space(SPACE_2))
        .w_full()
        .h(size_px(TRACK_CONTROLS_H))
        .overflow_hidden()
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
        .unwrap_or_else(|| i18n::track_untitled(index));
    if track.external {
        format!("{label}{}", i18n::TRACK_EXTERNAL_SUFFIX()).into()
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
        .flex()
        .items_center()
        .flex_shrink(1.0)
        .min_w(size_px(0.0))
        .max_w(size_px(220.0))
        .overflow_hidden()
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
        .child(div().min_w(size_px(0.0)).truncate().child(label))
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
        .min_w(size_px(STAGE_MIN_W))
        .min_h(size_px(VIDEO_HOST_MIN_H));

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
            theme.video_letterbox()
        } else {
            theme.bg_card()
        })
        .when(!is_fullscreen, |s| {
            s.border_1().border_color(theme.border())
        })
        .overflow_hidden();

    // Near-invisible occluding fill so GPUI hit-tests the stage even when the
    // HWND video plate sits above the compositor (click-through on the host).
    // In fullscreen leave the bottom hot-zone free so the first click reveals
    // chrome instead of toggling play/pause.
    let toggle_layer = div()
        .id("player-stage-toggle")
        .absolute()
        .top(size_px(0.0))
        .left(size_px(0.0))
        .right(size_px(0.0))
        .bottom(size_px(if is_fullscreen {
            OVERLAY_CUTOUT_LOGICAL
        } else {
            0.0
        }))
        .bg(theme.hit_test_fill())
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
                        .w(size_px(if is_idle_logo { COVER_IDLE } else { COVER_ART }))
                        .h(size_px(if is_idle_logo { COVER_IDLE } else { COVER_ART }))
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

    // Audio stage: cover (or thumb-audio fallback) is the only surface content.
    // Do not stack an absolute bounds canvas over it — that blanked artwork.
    // Fullscreen immersive hot-zone uses window bounds when stage canvas is
    // absent (see `update_immersive_chrome_hotzone`).
    let _ = on_bounds;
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
    // Stable element id so focus is not dropped when the icon swaps.
    let (fullscreen_icon, fullscreen_tip) = if immersive {
        (IconName::Minimize2, i18n::TIP_EXIT_FULLSCREEN())
    } else {
        (IconName::Maximize, i18n::TIP_FULLSCREEN())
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
            "player-inline-fullscreen",
            fullscreen_icon,
            fullscreen_tip,
            theme.bg_tertiary(),
            true,
            move |event, window, app| on_fullscreen(event, window, app),
        ))
}
