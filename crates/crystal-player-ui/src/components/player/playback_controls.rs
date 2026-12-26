//! Bottom / stage playback control bar — icon transport + tooltips.

use crate::components::common::{TextTooltip, icon_button};
use crate::components::icons::IconName;
use crate::i18n;
use crate::theme::{
    CLOCK_LABEL_MIN_W, CONTROL_HIT, FONT_BODY, FONT_CAPTION, PLAYBACK_BAR_HEIGHT, RADIUS_MD,
    RADIUS_SM, SPACE_1, SPACE_2, SPACE_3, SPACE_4, TITLE_BLOCK_MAX_W, TITLE_BLOCK_MIN_W,
    TRACK_HEIGHT_PROGRESS, TRACK_HEIGHT_VOLUME, TRACK_HIT_H, Theme, VOLUME_PCT_MIN_W,
    VOLUME_TRACK_W, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{
    App, Bounds, ClickEvent, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, Pixels,
    Rgba, SharedString, StatefulInteractiveElement, Window, canvas, div, prelude::*, relative,
};
use std::rc::Rc;

/// Simple click callback shared by transport controls.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
/// Layout bounds callback for scrubber tracks.
pub type BoundsHandler = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static>;
/// Mouse-down callback shared by scrubber tracks.
pub type TrackDownHandler = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>;

/// Callbacks wired by the shell into the control bar / stage strip.
pub struct PlaybackControlHandlers {
    pub on_toggle: ClickHandler,
    pub on_stop: ClickHandler,
    pub on_load_demo: ClickHandler,
    pub on_previous: ClickHandler,
    pub on_next: ClickHandler,
    pub on_seek_back: ClickHandler,
    pub on_seek_forward: ClickHandler,
    pub on_toggle_mute: ClickHandler,
    pub on_volume_down: ClickHandler,
    pub on_volume_up: ClickHandler,
    pub on_cycle_speed: ClickHandler,
    pub on_progress_down: TrackDownHandler,
    pub on_volume_track_down: TrackDownHandler,
    pub on_progress_bounds: BoundsHandler,
    pub on_volume_bounds: BoundsHandler,
    pub on_cancel_load: ClickHandler,
    /// Reveal the cancel-load control after a slow pending load (shell-gated).
    pub show_cancel_load: bool,
}

/// Layout style for the shared transport chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsLayout {
    /// Global bottom bar (title + transport + volume).
    BottomBar,
    /// Compact strip under the Player stage (no side title column).
    StageStrip,
}

/// Renders the bottom playback controls bar with progress and volume tracks.
pub fn playback_controls(
    snapshot: &PlaybackSnapshot,
    status_message: Option<&str>,
    handlers: &PlaybackControlHandlers,
) -> impl IntoElement {
    playback_controls_layout(
        snapshot,
        status_message,
        ControlsLayout::BottomBar,
        handlers,
        None,
        false,
    )
}

/// Stage-local transport used under the Player artwork / video host.
///
/// `trailing` is appended after the volume cluster (far right) — used for the
/// fullscreen / exit-fullscreen control. When `immersive` is true the strip
/// starts fully transparent and only paints at full opacity while hovered.
pub fn stage_playback_controls(
    snapshot: &PlaybackSnapshot,
    handlers: &PlaybackControlHandlers,
    trailing: Option<gpui::AnyElement>,
    immersive: bool,
) -> impl IntoElement {
    playback_controls_layout(
        snapshot,
        None,
        ControlsLayout::StageStrip,
        handlers,
        trailing,
        immersive,
    )
}

fn playback_controls_layout(
    snapshot: &PlaybackSnapshot,
    status_message: Option<&str>,
    layout: ControlsLayout,
    handlers: &PlaybackControlHandlers,
    trailing: Option<gpui::AnyElement>,
    immersive: bool,
) -> gpui::AnyElement {
    let theme = Theme::current();
    let title: SharedString = if snapshot.is_load_pending {
        i18n::STATE_LOADING_ELLIPSIS().into()
    } else if snapshot.current_media.is_some() {
        snapshot.title().into()
    } else {
        i18n::NO_MEDIA().into()
    };
    let title_tooltip = title.clone();
    let state_label: SharedString = i18n::snapshot_state_label(snapshot).into();
    let position_label: SharedString = snapshot.position_label().into();
    let duration_label: SharedString = snapshot.duration_label().into();
    let _ = status_message;
    let play_icon = if snapshot.is_playing() {
        IconName::Pause
    } else {
        IconName::Play
    };
    let mute_icon = if snapshot.is_muted {
        IconName::VolumeX
    } else {
        IconName::Volume2
    };
    let volume_label: SharedString = format!("{:.0}%", snapshot.volume * 100.0).into();
    let speed_label: SharedString = format!("{:.2}x", snapshot.speed).into();
    let progress = snapshot.progress_ratio();
    let volume = snapshot.volume.clamp(0.0, 1.0);
    let can_seek = snapshot.duration.is_some()
        && snapshot.current_media.is_some()
        && !snapshot.is_load_pending;
    let can_stop = snapshot.current_media.is_some() && !snapshot.is_load_pending;
    let is_stage = layout == ControlsLayout::StageStrip;

    let on_toggle = handlers.on_toggle.clone();
    let on_stop = handlers.on_stop.clone();
    let on_load_demo = handlers.on_load_demo.clone();
    let on_previous = handlers.on_previous.clone();
    let on_next = handlers.on_next.clone();
    let on_seek_back = handlers.on_seek_back.clone();
    let on_seek_forward = handlers.on_seek_forward.clone();
    let on_toggle_mute = handlers.on_toggle_mute.clone();
    let on_volume_down = handlers.on_volume_down.clone();
    let on_volume_up = handlers.on_volume_up.clone();
    let on_cycle_speed = handlers.on_cycle_speed.clone();
    let on_progress_down = handlers.on_progress_down.clone();
    let on_volume_track_down = handlers.on_volume_track_down.clone();
    let on_progress_bounds = handlers.on_progress_bounds.clone();
    let on_volume_bounds = handlers.on_volume_bounds.clone();
    let on_cancel_load = handlers.on_cancel_load.clone();

    let progress_row = div()
        .flex()
        .items_center()
        .gap(space(SPACE_3))
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .min_w(size_px(CLOCK_LABEL_MIN_W))
                .child(position_label),
        )
        .child(progress_track(
            progress,
            can_seek,
            theme,
            on_progress_down,
            on_progress_bounds,
        ))
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .min_w(size_px(CLOCK_LABEL_MIN_W))
                .child(duration_label),
        );

    // Fixed-width cancel slot so revealing the button does not shift transport.
    // Visibility is delayed by the shell until the load has been pending long enough.
    let cancel_slot = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(size_px(CONTROL_HIT))
        .h(size_px(CONTROL_HIT))
        .when(handlers.show_cancel_load, {
            let on_cancel_load = on_cancel_load.clone();
            move |slot| {
                slot.child(icon_button(
                    "ctrl-cancel-load",
                    IconName::X,
                    i18n::TIP_CANCEL_LOAD(),
                    theme.bg_tertiary(),
                    true,
                    move |event, window, app| on_cancel_load(event, window, app),
                ))
            }
        });

    let transport = div()
        .flex()
        .items_center()
        .gap(space(SPACE_2))
        .child(cancel_slot)
        // Stage strip stays stable — load demo lives on Home / bottom bar only.
        .when(!is_stage, |row| {
            row.child(text_control_button(
                "ctrl-load-demo",
                i18n::BTN_LOAD_DEMO(),
                i18n::TIP_LOAD_DEMO(),
                theme.bg_tertiary(),
                true,
                move |e, w, a| on_load_demo(e, w, a),
            ))
        })
        .child(icon_button(
            "ctrl-prev",
            IconName::SkipBack,
            i18n::TIP_PREV(),
            theme.bg_tertiary(),
            snapshot.has_previous,
            move |e, w, a| on_previous(e, w, a),
        ))
        .child(icon_button(
            "ctrl-seek-back",
            IconName::Rewind,
            i18n::TIP_SEEK_BACK(),
            theme.bg_tertiary(),
            can_seek,
            move |e, w, a| on_seek_back(e, w, a),
        ))
        .child(icon_button(
            "ctrl-stop",
            IconName::Square,
            i18n::TIP_STOP(),
            theme.bg_tertiary(),
            can_stop,
            move |e, w, a| on_stop(e, w, a),
        ))
        .child(icon_button(
            "ctrl-play",
            play_icon,
            i18n::TIP_PLAY_PAUSE(),
            theme.accent(),
            true,
            move |e, w, a| on_toggle(e, w, a),
        ))
        .child(icon_button(
            "ctrl-seek-forward",
            IconName::FastForward,
            i18n::TIP_SEEK_FORWARD(),
            theme.bg_tertiary(),
            can_seek,
            move |e, w, a| on_seek_forward(e, w, a),
        ))
        .child(icon_button(
            "ctrl-next",
            IconName::SkipForward,
            i18n::TIP_NEXT(),
            theme.bg_tertiary(),
            snapshot.has_next,
            move |e, w, a| on_next(e, w, a),
        ))
        .child(text_control_button(
            "ctrl-speed",
            speed_label,
            i18n::TIP_CYCLE_SPEED(),
            theme.bg_tertiary(),
            true,
            move |e, w, a| on_cycle_speed(e, w, a),
        ));

    // Volume cluster; optional trailing control (fullscreen) sits at the far right.
    let volume_row = div()
        .flex()
        .items_center()
        .gap(space(SPACE_2))
        .flex_none()
        .child(icon_button(
            "ctrl-mute",
            mute_icon,
            i18n::TIP_MUTE(),
            theme.bg_tertiary(),
            true,
            move |e, w, a| on_toggle_mute(e, w, a),
        ))
        .child(icon_button(
            "ctrl-volume-down",
            IconName::Minus,
            i18n::TIP_VOLUME_DOWN(),
            theme.bg_tertiary(),
            true,
            move |e, w, a| on_volume_down(e, w, a),
        ))
        .child(volume_track(
            volume,
            theme,
            on_volume_track_down,
            on_volume_bounds,
        ))
        .child(icon_button(
            "ctrl-volume-up",
            IconName::Plus,
            i18n::TIP_VOLUME_UP(),
            theme.bg_tertiary(),
            true,
            move |e, w, a| on_volume_up(e, w, a),
        ))
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_secondary())
                .min_w(size_px(VOLUME_PCT_MIN_W))
                .child(volume_label),
        )
        .when_some(trailing, |row, trailing| row.child(trailing));

    if is_stage {
        return div()
            .id(if immersive {
                "player-stage-controls-immersive"
            } else {
                "player-stage-controls"
            })
            .flex()
            .flex_col()
            .w_full()
            .gap(space(SPACE_2))
            .px(space(SPACE_2))
            .py(space(SPACE_2))
            .rounded(radius(RADIUS_MD))
            .bg(if immersive {
                gpui::rgba(0x00000000)
            } else {
                theme.bg_secondary()
            })
            .border_1()
            .border_color(if immersive {
                gpui::rgba(0x00000000)
            } else {
                theme.border()
            })
            .child(progress_row)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .gap(space(SPACE_3))
                    .child(transport)
                    .child(volume_row),
            )
            .into_any_element();
    }

    div()
        .flex()
        .flex_col()
        .justify_center()
        .w_full()
        .h(size_px(PLAYBACK_BAR_HEIGHT))
        .px(space(SPACE_4))
        .py(space(SPACE_2))
        .gap(space(SPACE_2))
        .bg(theme.bg_secondary())
        .border_t_1()
        .border_color(theme.border())
        .child(progress_row)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .gap(space(SPACE_3))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space(SPACE_1))
                        .min_w(size_px(TITLE_BLOCK_MIN_W))
                        .max_w(size_px(TITLE_BLOCK_MAX_W))
                        .child(
                            div()
                                .id("playback-bottom-title")
                                .w_full()
                                .min_w(size_px(0.0))
                                .text_size(font_size(FONT_BODY))
                                .text_color(theme.text_primary())
                                .truncate()
                                .tooltip(move |_, cx| {
                                    TextTooltip::view_full(title_tooltip.clone(), cx)
                                })
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(state_label),
                        ),
                )
                .child(transport)
                .child(volume_row),
        )
        .into_any_element()
}

fn progress_track(
    progress: f32,
    interactive: bool,
    theme: Theme,
    on_down: TrackDownHandler,
    on_bounds: BoundsHandler,
) -> impl IntoElement {
    let fill = progress.clamp(0.0, 1.0);

    div()
        .id("progress-track")
        .relative()
        .flex_1()
        // Larger hit area; visual track stays TRACK_HEIGHT_PROGRESS via inner fill row.
        .h(size_px(TRACK_HIT_H))
        .flex()
        .items_center()
        .cursor_pointer()
        .when(interactive, |this| {
            this.on_mouse_down(MouseButton::Left, move |e, w, a| on_down(e, w, a))
        })
        .child(
            div()
                .relative()
                .w_full()
                .h(size_px(TRACK_HEIGHT_PROGRESS))
                .rounded(radius(RADIUS_SM))
                .bg(theme.bg_tertiary())
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h_full()
                        .w(relative(fill))
                        .bg(theme.accent()),
                )
                .child(
                    canvas(
                        move |bounds, window, cx| {
                            on_bounds(bounds, window, cx);
                        },
                        |_bounds, (), _window, _cx| {},
                    )
                    .absolute()
                    .size_full(),
                ),
        )
}

fn volume_track(
    volume: f32,
    theme: Theme,
    on_down: TrackDownHandler,
    on_bounds: BoundsHandler,
) -> impl IntoElement {
    let fill = volume.clamp(0.0, 1.0);

    div()
        .id("volume-track")
        .relative()
        .w(size_px(VOLUME_TRACK_W))
        .h(size_px(TRACK_HIT_H))
        .flex()
        .items_center()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |e, w, a| on_down(e, w, a))
        .child(
            div()
                .relative()
                .w_full()
                .h(size_px(TRACK_HEIGHT_VOLUME))
                .rounded(radius(RADIUS_SM))
                .bg(theme.bg_tertiary())
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h_full()
                        .w(relative(fill))
                        .bg(theme.accent()),
                )
                .child(
                    canvas(
                        move |bounds, window, cx| {
                            on_bounds(bounds, window, cx);
                        },
                        |_bounds, (), _window, _cx| {},
                    )
                    .absolute()
                    .size_full(),
                ),
        )
}

fn text_control_button(
    id: &'static str,
    label: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    background: Rgba,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = Theme::current();
    let label = label.into();
    let tooltip = tooltip.into();

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(size_px(CONTROL_HIT))
        .px(space(SPACE_3))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .text_size(font_size(FONT_CAPTION))
        .text_color(theme.text_primary())
        .opacity(if enabled { 1.0 } else { 0.4 })
        .tooltip(move |_, cx| TextTooltip::view(tooltip.clone(), cx))
        .when(enabled, |this| {
            this.hover(|style| style.opacity(0.9))
                .active(|style| style.opacity(0.75))
                .cursor_pointer()
                .on_click(on_click)
        })
        .when(!enabled, |this| this.cursor_default())
        .child(label)
}
