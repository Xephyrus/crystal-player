//! Client-drawn title bar and window appearance helpers for AppShell.

use super::*;
use crate::components::common::TextTooltip;
use crate::components::icons::{IconName, icon};
use crate::i18n;
use crate::theme::{SPACE_1, TITLE_BAR_HEIGHT, size_px, space};
use crystal_player_application::UiAppearance;
use gpui::{WindowAppearance, WindowControlArea};

pub(super) fn resolve_appearance(settings: UiAppearance, window: WindowAppearance) -> UiAppearance {
    match settings {
        UiAppearance::System => match window {
            WindowAppearance::Light | WindowAppearance::VibrantLight => UiAppearance::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => UiAppearance::Dark,
        },
        // Default and Dark share the same dark token set for Theme::install.
        UiAppearance::Default => UiAppearance::Dark,
        other => other,
    }
}

/// Client-drawn caption strip for `appears_transparent` titlebars.
///
/// Caption buttons intentionally omit [`WindowControlArea`] so Windows does not
/// show a second (system/white) tooltip on top of our dark [`TextTooltip`].
pub(super) fn title_bar_strip(theme: Theme, is_maximized: bool) -> impl IntoElement {
    let maximize_tip: SharedString = if is_maximized {
        i18n::TIP_WINDOW_RESTORE().into()
    } else {
        i18n::TIP_WINDOW_MAXIMIZE().into()
    };
    let maximize_icon = if is_maximized {
        IconName::CaptionRestore
    } else {
        IconName::CaptionMaximize
    };

    div()
        .id("title-bar-strip")
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .w_full()
        .h(size_px(TITLE_BAR_HEIGHT))
        .pl(space(SPACE_1))
        .pr_0()
        .bg(theme.bg_secondary())
        .border_b_1()
        .border_color(theme.border())
        .occlude()
        .child(
            div()
                .id("title-bar-drag")
                .flex()
                .flex_1()
                .items_center()
                .h_full()
                .min_w(size_px(0.0))
                .pl(space(SPACE_1))
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .text_size(crate::theme::font_size(crate::theme::FONT_CAPTION))
                        .text_color(theme.text_secondary())
                        .child(i18n::BRAND_NAME()),
                ),
        )
        .child(
            div()
                .id("title-bar-controls")
                .flex()
                .flex_none()
                .items_center()
                .h_full()
                .child(caption_button(
                    "win-minimize",
                    IconName::CaptionMinus,
                    i18n::TIP_WINDOW_MINIMIZE(),
                    theme,
                    false,
                    |_, window, _| window.minimize_window(),
                ))
                .child(caption_button(
                    "win-maximize",
                    maximize_icon,
                    maximize_tip,
                    theme,
                    false,
                    |_, window, _| window.zoom_window(),
                ))
                .child(caption_button(
                    "win-close",
                    IconName::CaptionClose,
                    i18n::TIP_WINDOW_CLOSE(),
                    theme,
                    true,
                    |_, window, _| window.remove_window(),
                )),
        )
}

/// Windows-style caption hit width (flush to the right edge of the strip).
const CAPTION_BUTTON_WIDTH: f32 = 46.0;
/// Caption glyph box on a 40px title bar. The caption paths use a 14-unit
/// optical box inside the 24-unit viewBox, so 16px here paints ~9.5px glyphs
/// (matching Windows' 10px caption glyph while keeping the hit target 46px).
const CAPTION_ICON_SIZE: f32 = 16.0;

fn caption_button(
    id: &'static str,
    name: IconName,
    tooltip: impl Into<SharedString>,
    theme: Theme,
    is_close: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let tooltip = tooltip.into();
    // Close always paints white on `#E81123`; other captions follow theme text.
    let icon_color = if is_close {
        gpui::rgb(0xFFFFFF)
    } else {
        theme.text_primary()
    };
    // Classic Windows caption red at rest; slightly darker on hover.
    // Do NOT set WindowControlArea here — that maps to HTCLOSE/HTMINBUTTON and
    // makes Windows draw a second (white) system tooltip beside ours.
    let idle_bg = if is_close {
        theme.window_close()
    } else {
        gpui::rgba(0x0000_0000)
    };
    let hover_bg = if is_close {
        theme.window_close_hover()
    } else {
        theme.bg_tertiary()
    };

    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(size_px(CAPTION_BUTTON_WIDTH))
        .h_full()
        .bg(idle_bg)
        .tooltip(move |_, cx| TextTooltip::view(tooltip.clone(), cx))
        .cursor_pointer()
        .hover(|style| style.bg(hover_bg))
        .on_click(on_click)
        .child(icon(name, icon_color, CAPTION_ICON_SIZE))
}
