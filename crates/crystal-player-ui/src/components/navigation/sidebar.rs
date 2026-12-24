//! Application sidebar with brand logo and icon navigation.

use super::navigation_item;
use crate::i18n;
use crate::theme::{
    FONT_BRAND, FONT_CAPTION, SIDEBAR_WIDTH, SPACE_1, SPACE_2, SPACE_3, SPACE_4, Theme, font_size,
    size_px, space,
};
use crystal_player_application::NavigationSection;
use crystal_player_common::resolve_brand_logo_path;
use gpui::{AnyElement, FontWeight, IntoElement, ObjectFit, div, img, prelude::*};

/// Renders the left navigation sidebar.
pub fn sidebar(current: NavigationSection, items: Vec<AnyElement>) -> impl IntoElement {
    let theme = Theme::current();
    let section_caption: gpui::SharedString =
        format!("{} · {}", i18n::SECTION_PREFIX(), i18n::nav_label(current)).into();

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
        .child(brand_header(theme))
        .child(
            div()
                .mb(space(SPACE_2))
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(section_caption),
        )
        .children(items)
}

fn brand_header(theme: Theme) -> impl IntoElement {
    let logo = resolve_brand_logo_path().map(|path| {
        img(path)
            .w(size_px(36.0))
            .h(size_px(36.0))
            .object_fit(ObjectFit::Contain)
            .flex_shrink_0()
    });

    div()
        .mb(space(SPACE_3))
        .flex()
        .items_center()
        .gap(space(SPACE_3))
        .children(logo)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space(SPACE_1))
                .child(
                    div()
                        .text_size(font_size(FONT_BRAND))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary())
                        .child(i18n::BRAND_NAME()),
                )
                .child(
                    div()
                        .w(size_px(28.0))
                        .h(size_px(2.0))
                        .rounded(size_px(1.0))
                        .bg(theme.accent()),
                ),
        )
}

/// Convenience helper used by the shell to build sidebar entries.
pub fn build_nav_item(
    section: NavigationSection,
    is_active: bool,
    on_select: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    navigation_item(section, is_active, on_select).into_any_element()
}
