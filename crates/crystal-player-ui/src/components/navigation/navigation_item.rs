//! Single sidebar navigation entry.

use crate::theme::{FONT_BODY, RADIUS_MD, SPACE_2, SPACE_3, Theme, font_size, radius, space};
use crystal_player_application::NavigationSection;
use gpui::{ClickEvent, IntoElement, SharedString, Window, div, prelude::*};

/// Builds a clickable sidebar navigation item.
pub fn navigation_item(
    section: NavigationSection,
    is_active: bool,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let theme = Theme;
    let label: SharedString = section.label().into();
    let background = if is_active {
        theme.bg_tertiary()
    } else {
        theme.bg_secondary()
    };
    let text_color = if is_active {
        theme.text_primary()
    } else {
        theme.text_secondary()
    };

    div()
        .id(SharedString::from(format!("nav-{}", section.label())))
        .flex()
        .items_center()
        .w_full()
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .text_size(font_size(FONT_BODY))
        .text_color(text_color)
        .hover(|style| style.bg(theme.bg_tertiary()))
        .cursor_pointer()
        .child(label)
        .on_click(on_select)
}
