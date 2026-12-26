//! Application sidebar with brand logo and icon navigation.

use super::navigation_item;
use crate::i18n;
use crate::theme::{
    BRAND_LOGO, FONT_BRAND, FONT_CAPTION, SIDEBAR_WIDTH, SPACE_2, SPACE_3, SPACE_4, Theme,
    font_size, size_px, space,
};
use crystal_player_application::NavigationSection;
use crystal_player_common::resolve_brand_logo_path;
use gpui::{
    AnyElement, FontWeight, HighlightStyle, IntoElement, ObjectFit, StyledText, div, img,
    prelude::*,
};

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
        .child(brand_header())
        .child(
            div()
                .mb(space(SPACE_2))
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(section_caption),
        )
        .children(items)
}

fn brand_header() -> impl IntoElement {
    let logo = resolve_brand_logo_path().map(|path| {
        img(path)
            .w(size_px(BRAND_LOGO))
            .h(size_px(BRAND_LOGO))
            .object_fit(ObjectFit::Contain)
            .flex_shrink_0()
    });

    div()
        .mb(space(SPACE_3))
        .flex()
        .items_center()
        .gap(space(SPACE_3))
        .children(logo)
        .child(brand_text(FONT_BRAND))
}

/// Brand wordmark: ice-blue → deep-slate per-glyph gradient text (vector,
/// no large bitmap or underline decoration).
pub fn brand_text(size: f32) -> impl IntoElement {
    let text = i18n::BRAND_NAME();
    let light = Theme::current().is_light();
    let chars: Vec<char> = text.chars().collect();
    let count = chars.len();
    let mut offset = 0;
    let mut highlights = Vec::with_capacity(count);
    for (index, character) in chars.iter().enumerate() {
        let t = if count > 1 {
            index as f32 / (count - 1) as f32
        } else {
            0.0
        };
        let next = offset + character.len_utf8();
        highlights.push((
            offset..next,
            HighlightStyle {
                color: Some(brand_gradient_color(t, light)),
                ..Default::default()
            },
        ));
        offset = next;
    }
    div()
        .text_size(font_size(size))
        .font_weight(FontWeight::SEMIBOLD)
        .child(StyledText::new(text).with_highlights(highlights))
}

fn brand_gradient_color(t: f32, light: bool) -> gpui::Hsla {
    // Ice blue → deep slate, matching the crystal logo faceting.
    let (start, end) = if light {
        (0x2E7F9A_u32, 0x334A5Cu32)
    } else {
        (0xD8F4FF, 0x526273)
    };
    let t = t.clamp(0.0, 1.0);
    let mix = |shift: u32| {
        let a = ((start >> shift) & 0xFF) as f32;
        let b = ((end >> shift) & 0xFF) as f32;
        ((a + (b - a) * t).round() as u32) & 0xFF
    };
    gpui::rgb((mix(16) << 16) | (mix(8) << 8) | mix(0)).into()
}

/// Convenience helper used by the shell to build sidebar entries.
pub fn build_nav_item(
    section: NavigationSection,
    is_active: bool,
    on_select: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    navigation_item(section, is_active, on_select).into_any_element()
}
