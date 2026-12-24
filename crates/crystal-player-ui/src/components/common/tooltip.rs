//! Lightweight text tooltip view for control chrome.

use crate::theme::{FONT_CAPTION, RADIUS_SM, SPACE_2, SPACE_3, Theme, font_size, radius, space};
use gpui::{
    AnyView, App, AppContext, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
};

/// Small floating label used with GPUI's `.tooltip(...)` builder.
pub struct TextTooltip {
    text: SharedString,
}

impl TextTooltip {
    /// Builds an [`AnyView`] suitable for [`gpui::StatefulInteractiveElement::tooltip`].
    pub fn view(text: impl Into<SharedString>, cx: &mut App) -> AnyView {
        cx.new(|_| Self { text: text.into() }).into()
    }
}

impl Render for TextTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let theme = Theme::current();
        div()
            .px(space(SPACE_3))
            .py(space(SPACE_2))
            .rounded(radius(RADIUS_SM))
            .bg(theme.bg_card())
            .border_1()
            .border_color(theme.border())
            .text_size(font_size(FONT_CAPTION))
            .text_color(theme.text_primary())
            .child(self.text.clone())
    }
}
