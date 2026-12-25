//! Icon-only button with hover/active/disabled and a Chinese tooltip.

use crate::components::common::TextTooltip;
use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::theme::{CONTROL_HIT, RADIUS_MD, Theme, radius, size_px};
use gpui::{
    App, ClickEvent, IntoElement, Rgba, SharedString, StatefulInteractiveElement, Window, div,
    prelude::*,
};

/// Builds a square icon control used by the playback bar and page chrome.
pub fn icon_button(
    id: impl Into<SharedString>,
    name: IconName,
    tooltip: impl Into<SharedString>,
    background: Rgba,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    icon_button_themed(
        id,
        name,
        tooltip,
        background,
        enabled,
        Theme::default(),
        on_click,
    )
}

/// Theme-aware icon button (hit size from [`CONTROL_HIT`]).
pub fn icon_button_themed(
    id: impl Into<SharedString>,
    name: IconName,
    tooltip: impl Into<SharedString>,
    background: Rgba,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let tooltip = tooltip.into();
    let icon_color = if enabled {
        if background == theme.accent() {
            theme.on_accent()
        } else {
            theme.text_primary()
        }
    } else {
        theme.text_muted()
    };

    div()
        .id(id)
        .aria_label(tooltip.clone())
        .flex()
        .items_center()
        .justify_center()
        .w(size_px(CONTROL_HIT))
        .h(size_px(CONTROL_HIT))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .border_1()
        .border_color(background)
        .opacity(if enabled { 1.0 } else { 0.4 })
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
        .child(icon(name, icon_color, ICON_SIZE))
}
