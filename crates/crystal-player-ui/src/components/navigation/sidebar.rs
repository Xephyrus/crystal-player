//! Application sidebar.

use super::navigation_item;
use crate::theme::{
    FONT_BRAND, FONT_CAPTION, SIDEBAR_WIDTH, SPACE_2, SPACE_3, SPACE_4, Theme, font_size, size_px,
    space,
};
use crystal_player_application::NavigationSection;
use crystal_player_common::APP_NAME;
use gpui::{AnyElement, IntoElement, div, prelude::*};

/// Renders the left navigation sidebar.
pub fn sidebar(current: NavigationSection, items: Vec<AnyElement>) -> impl IntoElement {
    let theme = Theme;

    div()
        .flex()
        .flex_col()
        .w(size_px(SIDEBAR_WIDTH))
        .h_full()
        .bg(theme.bg_secondary())
        .border_r_1()
        .border_color(theme.border())
        .p(space(SPACE_4))
        .gap(space(SPACE_2))
        .child(
            div()
                .mb(space(SPACE_3))
                .text_size(font_size(FONT_BRAND))
                .text_color(theme.accent())
                .child(APP_NAME),
        )
        .child(
            div()
                .mb(space(SPACE_2))
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(format!("Section · {}", current.label())),
        )
        .children(items)
}

/// Convenience helper used by the shell to build sidebar entries.
pub fn build_nav_item(
    section: NavigationSection,
    is_active: bool,
    on_select: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    navigation_item(section, is_active, on_select).into_any_element()
}
