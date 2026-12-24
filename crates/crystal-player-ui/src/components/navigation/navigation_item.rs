//! Single sidebar navigation entry (icon + Chinese label).

use crate::components::icons::{ICON_SIZE, IconName, icon};
use crate::i18n;
use crate::theme::{FONT_BODY, RADIUS_MD, SPACE_2, SPACE_3, Theme, font_size, radius, space};
use crystal_player_application::NavigationSection;
use gpui::{ClickEvent, IntoElement, SharedString, Window, div, prelude::*};

/// Builds a clickable sidebar navigation item.
pub fn navigation_item(
    section: NavigationSection,
    is_active: bool,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let theme = Theme::current();
    let label: SharedString = i18n::nav_label(section).into();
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
    let icon_name = nav_icon(section);

    div()
        .id(SharedString::from(format!("nav-{}", section.label())))
        .flex()
        .items_center()
        .gap(space(SPACE_3))
        .w_full()
        .px(space(SPACE_3))
        .py(space(SPACE_2))
        .rounded(radius(RADIUS_MD))
        .bg(background)
        .text_size(font_size(FONT_BODY))
        .text_color(text_color)
        .hover(|style| style.bg(theme.bg_tertiary()))
        .cursor_pointer()
        .child(icon(icon_name, text_color, ICON_SIZE))
        .child(label)
        .on_click(on_select)
}

fn nav_icon(section: NavigationSection) -> IconName {
    match section {
        NavigationSection::Home => IconName::Home,
        NavigationSection::Player => IconName::Clapperboard,
        NavigationSection::Library => IconName::Library,
        NavigationSection::Playlist => IconName::ListMusic,
        NavigationSection::History => IconName::History,
        NavigationSection::Favorites => IconName::Star,
        NavigationSection::Settings => IconName::Settings,
    }
}
