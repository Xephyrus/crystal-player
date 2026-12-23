//! Bottom playback control bar placeholder.

use crate::theme::{
    FONT_BODY, FONT_CAPTION, PLAYBACK_BAR_HEIGHT, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4,
    Theme, font_size, radius, size_px, space,
};
use crystal_player_application::PlaybackSnapshot;
use gpui::{ClickEvent, IntoElement, Rgba, SharedString, Window, div, prelude::*};

/// Renders the bottom playback controls bar.
pub fn playback_controls(
    snapshot: &PlaybackSnapshot,
    status_message: Option<&str>,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_load_demo: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let theme = Theme;
    let title: SharedString = snapshot.title().into();
    let state_label: SharedString = snapshot.state_label().into();
    let progress_label: SharedString = snapshot.progress_label().into();
    let status: Option<SharedString> = status_message.map(SharedString::from);
    let play_label: SharedString = if snapshot.is_playing() {
        "Pause".into()
    } else {
        "Play".into()
    };
    let volume_label: SharedString = format!("Vol {:.0}%", snapshot.volume * 100.0).into();

    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .h(size_px(PLAYBACK_BAR_HEIGHT))
        .px(space(SPACE_4))
        .gap(space(SPACE_3))
        .bg(theme.bg_secondary())
        .border_t_1()
        .border_color(theme.border())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_1))
                .min_w(size_px(180.0))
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
                        .child(format!("{state_label} · {progress_label}")),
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
                .child(control_button(
                    "Load Demo",
                    theme.bg_tertiary(),
                    on_load_demo,
                ))
                .child(control_button(play_label, theme.accent(), on_toggle)),
        )
        .child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_secondary())
                .child(volume_label),
        )
}

fn control_button(
    label: impl Into<SharedString>,
    background: Rgba,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let theme = Theme;
    let label = label.into();

    div()
        .id(SharedString::from(format!("ctrl-{}", label)))
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .text_size(font_size(FONT_BODY))
        .text_color(theme.text_primary())
        .hover(|style| style.opacity(0.9))
        .cursor_pointer()
        .child(label)
        .on_click(on_click)
}
