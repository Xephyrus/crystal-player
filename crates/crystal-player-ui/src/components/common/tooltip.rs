//! Lightweight text tooltip view for control chrome.

use crate::theme::{
    FONT_CAPTION, RADIUS_SM, SPACE_2, SPACE_3, TOOLTIP_MAX_W, Theme, font_size, radius, size_px,
    space,
};
use gpui::{
    AnyView, App, AppContext, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
};

/// Approx. characters per line so soft-wrapped tips stay near [`TOOLTIP_MAX_W`].
const TOOLTIP_WRAP_CHARS: usize = 36;

/// Small floating label used with GPUI's `.tooltip(...)` builder.
pub struct TextTooltip {
    text: SharedString,
    /// Bottom-bar filenames use the full intrinsic width instead of wrapping.
    full_width: bool,
}

impl TextTooltip {
    /// Builds an [`AnyView`] suitable for [`gpui::StatefulInteractiveElement::tooltip`].
    pub fn view(text: impl Into<SharedString>, cx: &mut App) -> AnyView {
        cx.new(|_| Self {
            text: text.into(),
            full_width: false,
        })
        .into()
    }

    /// Full-width one-line variant for hover tips that must not clip a long name.
    pub fn view_full(text: impl Into<SharedString>, cx: &mut App) -> AnyView {
        cx.new(|_| Self {
            text: text.into(),
            full_width: true,
        })
        .into()
    }
}

impl Render for TextTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let theme = Theme::current();
        // GPUI lays tooltips out with `AvailableSpace::min_size()`. CSS
        // `max_w` + wrapping under MinContent collapses long titles to a
        // near-empty strip. Soft-wrap the string instead so each line keeps
        // an intrinsic width; `max_w` remains a hard safety cap.
        let body: SharedString = if self.full_width {
            self.text.replace(['\r', '\n'], " ").into()
        } else {
            soft_wrap_tooltip(&self.text, TOOLTIP_WRAP_CHARS).into()
        };
        let tooltip = div()
            .px(space(SPACE_3))
            .py(space(SPACE_2))
            .rounded(radius(RADIUS_SM))
            .bg(theme.bg_card())
            .border_1()
            .border_color(theme.border())
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_primary())
            .child(body);
        if self.full_width {
            tooltip
        } else {
            tooltip.max_w(size_px(TOOLTIP_MAX_W))
        }
    }
}

/// Soft-wraps a label for tooltip / in-panel hover tips (shared by [`TextTooltip`]).
pub fn format_tooltip_body(text: &str) -> SharedString {
    soft_wrap_tooltip(text, TOOLTIP_WRAP_CHARS).into()
}

/// Inserts newlines so a long single-line label fits within `max_chars` per line.
///
/// Prefer breaking after ASCII spaces; CJK / other scripts break at the limit.
fn soft_wrap_tooltip(text: &str, max_chars: usize) -> String {
    let flat = text.replace(['\r', '\n'], " ");
    if max_chars == 0 || flat.chars().count() <= max_chars {
        return flat;
    }

    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_chars = 0usize;

    for ch in flat.chars() {
        if current_chars >= max_chars {
            if let Some(space_at) = current.rfind(' ').filter(|&at| at > 0) {
                let rest = current[space_at + 1..].to_string();
                current.truncate(space_at);
                lines.push(std::mem::take(&mut current));
                current = rest;
                current_chars = current.chars().count();
            } else {
                lines.push(std::mem::take(&mut current));
                current_chars = 0;
            }
        }
        current.push(ch);
        current_chars += 1;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_short_tooltip_text_on_one_line() {
        assert_eq!(soft_wrap_tooltip("上移", 36), "上移");
    }

    #[test]
    fn should_soft_wrap_long_titles_near_max_chars() {
        let title = "a".repeat(80);
        let wrapped = soft_wrap_tooltip(&title, 36);
        assert!(wrapped.contains('\n'), "{wrapped}");
        for line in wrapped.lines() {
            assert!(line.chars().count() <= 36, "{line}");
        }
    }

    #[test]
    fn should_prefer_breaking_on_spaces() {
        let wrapped = soft_wrap_tooltip("hello world from crystal player app", 12);
        assert!(wrapped.contains('\n'), "{wrapped}");
        assert!(!wrapped.contains("wor\nld"), "{wrapped}");
    }
}
