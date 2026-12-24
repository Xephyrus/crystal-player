//! Bottom playback control bar (Phase 3.1).

use crate::components::common::TextTooltip;
use crate::theme::{
    FONT_BODY, FONT_CAPTION, PLAYBACK_BAR_HEIGHT, RADIUS_MD, RADIUS_SM, SPACE_1, SPACE_2, SPACE_3,
    SPACE_4, Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{
    App, Bounds, ClickEvent, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, Pixels,
    Rgba, SharedString, StatefulInteractiveElement, Window, canvas, div, prelude::*, px, relative,
};
use std::rc::Rc;

/// Callbacks wired by the shell into the control bar.
#[allow(clippy::type_complexity)]
pub struct PlaybackControlHandlers<
    Toggle,
    Stop,
    Load,
    Prev,
    Next,
    SeekBack,
    SeekFwd,
    Mute,
    VolDown,
    VolUp,
    CycleSpeed,
    ProgDown,
    VolTrackDown,
    ProgBounds,
    VolBounds,
> {
    pub on_toggle: Toggle,
    pub on_stop: Stop,
    pub on_load_demo: Load,
    pub on_previous: Prev,
    pub on_next: Next,
    pub on_seek_back: SeekBack,
    pub on_seek_forward: SeekFwd,
    pub on_toggle_mute: Mute,
    pub on_volume_down: VolDown,
    pub on_volume_up: VolUp,
    pub on_cycle_speed: CycleSpeed,
    pub on_progress_down: ProgDown,
    pub on_volume_track_down: VolTrackDown,
    pub on_progress_bounds: ProgBounds,
    pub on_volume_bounds: VolBounds,
    /// Cancels an in-flight non-blocking media load.
    pub on_cancel_load: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
}

/// Renders the bottom playback controls bar with progress and volume tracks.
#[allow(clippy::type_complexity)]
pub fn playback_controls<
    Toggle,
    Stop,
    Load,
    Prev,
    Next,
    SeekBack,
    SeekFwd,
    Mute,
    VolDown,
    VolUp,
    CycleSpeed,
    ProgDown,
    VolTrackDown,
    ProgBounds,
    VolBounds,
>(
    snapshot: &PlaybackSnapshot,
    status_message: Option<&str>,
    handlers: PlaybackControlHandlers<
        Toggle,
        Stop,
        Load,
        Prev,
        Next,
        SeekBack,
        SeekFwd,
        Mute,
        VolDown,
        VolUp,
        CycleSpeed,
        ProgDown,
        VolTrackDown,
        ProgBounds,
        VolBounds,
    >,
) -> impl IntoElement
where
    Toggle: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Stop: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Load: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Prev: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Next: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    SeekBack: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    SeekFwd: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Mute: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    VolDown: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    VolUp: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    CycleSpeed: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ProgDown: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    VolTrackDown: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ProgBounds: Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    VolBounds: Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
{
    let theme = Theme;
    let title: SharedString = snapshot.title().into();
    let state_label: SharedString = if snapshot.is_load_pending {
        "Loading…".into()
    } else {
        snapshot.state_label().into()
    };
    let position_label: SharedString = snapshot.position_label().into();
    let duration_label: SharedString = snapshot.duration_label().into();
    let status: Option<SharedString> = status_message.map(SharedString::from);
    let play_label: SharedString = if snapshot.is_playing() {
        "Pause".into()
    } else {
        "Play".into()
    };
    let mute_label: SharedString = if snapshot.is_muted {
        "Unmute".into()
    } else {
        "Mute".into()
    };
    let volume_label: SharedString = format!("{:.0}%", snapshot.volume * 100.0).into();
    let speed_label: SharedString = format!("{:.2}x", snapshot.speed).into();
    let progress = snapshot.progress_ratio();
    let volume = snapshot.volume.clamp(0.0, 1.0);
    let can_seek = snapshot.duration.is_some() && snapshot.current_media.is_some();
    let on_cancel_load = handlers.on_cancel_load.clone();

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
        .child(
            div()
                .flex()
                .items_center()
                .gap(space(SPACE_3))
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_muted())
                        .min_w(size_px(44.0))
                        .child(position_label),
                )
                .child(progress_track(
                    progress,
                    can_seek,
                    theme,
                    handlers.on_progress_down,
                    handlers.on_progress_bounds,
                ))
                .child(
                    div()
                        .text_size(font_size(FONT_CAPTION))
                        .text_color(theme.text_muted())
                        .min_w(size_px(44.0))
                        .child(duration_label),
                ),
        )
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
                        .min_w(size_px(160.0))
                        .max_w(size_px(240.0))
                        .child(
                            div()
                                .text_size(font_size(FONT_BODY))
                                .text_color(theme.text_primary())
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_muted())
                                .child(state_label),
                        )
                        .when_some(status, |this, message| {
                            this.child(
                                div()
                                    .text_size(font_size(FONT_CAPTION))
                                    .text_color(theme.error())
                                    .child(message),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space(SPACE_2))
                        .when(snapshot.is_load_pending, move |row| {
                            let on_cancel_load = on_cancel_load.clone();
                            row.child(control_button(
                                "ctrl-cancel-load",
                                "Cancel Load",
                                "Cancel in-flight media load",
                                theme.bg_tertiary(),
                                true,
                                move |event, window, app| on_cancel_load(event, window, app),
                            ))
                        })
                        .child(control_button(
                            "ctrl-load-demo",
                            "Load Demo",
                            "Load bundled demo track",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_load_demo,
                        ))
                        .child(control_button(
                            "ctrl-prev",
                            "Prev",
                            "Previous track (P)",
                            theme.bg_tertiary(),
                            snapshot.has_previous,
                            handlers.on_previous,
                        ))
                        .child(control_button(
                            "ctrl-seek-back",
                            "-10s",
                            "Seek back 10 seconds (←)",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_seek_back,
                        ))
                        .child(control_button(
                            "ctrl-stop",
                            "Stop",
                            "Stop playback (S)",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_stop,
                        ))
                        .child(control_button(
                            "ctrl-play",
                            play_label,
                            "Play / Pause (Space)",
                            theme.accent(),
                            true,
                            handlers.on_toggle,
                        ))
                        .child(control_button(
                            "ctrl-seek-forward",
                            "+10s",
                            "Seek forward 10 seconds (→)",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_seek_forward,
                        ))
                        .child(control_button(
                            "ctrl-next",
                            "Next",
                            "Next track (N)",
                            theme.bg_tertiary(),
                            snapshot.has_next,
                            handlers.on_next,
                        ))
                        .child(control_button(
                            "ctrl-speed",
                            speed_label,
                            "Cycle playback speed ([ / ])",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_cycle_speed,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space(SPACE_2))
                        .min_w(size_px(220.0))
                        .child(control_button(
                            "ctrl-mute",
                            mute_label,
                            "Mute / Unmute (M)",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_toggle_mute,
                        ))
                        .child(control_button(
                            "ctrl-volume-down",
                            "−",
                            "Volume down (↓)",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_volume_down,
                        ))
                        .child(volume_track(
                            volume,
                            theme,
                            handlers.on_volume_track_down,
                            handlers.on_volume_bounds,
                        ))
                        .child(control_button(
                            "ctrl-volume-up",
                            "+",
                            "Volume up (↑)",
                            theme.bg_tertiary(),
                            true,
                            handlers.on_volume_up,
                        ))
                        .child(
                            div()
                                .text_size(font_size(FONT_CAPTION))
                                .text_color(theme.text_secondary())
                                .min_w(size_px(36.0))
                                .child(volume_label),
                        ),
                ),
        )
}

fn progress_track(
    progress: f32,
    interactive: bool,
    theme: Theme,
    on_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_bounds: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fill = progress.clamp(0.0, 1.0);

    div()
        .id("progress-track")
        .relative()
        .flex_1()
        .h(px(10.0))
        .rounded(radius(RADIUS_SM))
        .bg(theme.bg_tertiary())
        .overflow_hidden()
        .when(interactive, |this| {
            this.cursor_pointer()
                .on_mouse_down(MouseButton::Left, on_down)
        })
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
        )
}

fn volume_track(
    volume: f32,
    theme: Theme,
    on_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_bounds: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fill = volume.clamp(0.0, 1.0);

    div()
        .id("volume-track")
        .relative()
        .w(size_px(88.0))
        .h(px(8.0))
        .rounded(radius(RADIUS_SM))
        .bg(theme.bg_tertiary())
        .overflow_hidden()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, on_down)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(relative(fill))
                .bg(theme.success()),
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
        )
}

fn control_button(
    id: &'static str,
    label: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    background: Rgba,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = Theme;
    let label = label.into();
    let tooltip = tooltip.into();

    div()
        // Callers pass a stable, unique id so changing the label (Play/Pause,
        // Mute/Unmute, speed) does not remount state or collide with siblings.
        .id(id)
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .text_size(font_size(FONT_BODY))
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
