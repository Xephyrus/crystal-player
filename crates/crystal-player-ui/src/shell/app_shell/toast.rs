//! Floating status/error toasts for AppShell.

use super::*;
use crate::components::icons::{IconName, icon};
use crate::i18n;
use crate::theme::{
    FONT_CAPTION, RADIUS_MD, SPACE_1, SPACE_2, SPACE_3, SPACE_4, Theme, font_size, radius, size_px,
    space,
};
use gpui::{AnyElement, IntoElement, StatefulInteractiveElement, div};

const MAX_TOASTS: usize = 3;
const MAX_TOAST_CHARS: usize = 280;

impl AppShell {
    /// Pulls a changed AppState status into the floating toast list.
    pub(super) fn sync_status_toast(&mut self) {
        let current = self.state.status_message().map(str::to_owned);
        if current == self.last_seen_status {
            return;
        }
        self.last_seen_status = current.clone();
        if let Some(message) = current {
            self.push_toast(message, self.state.status_is_error());
        }
    }

    /// Forces the next status read to be treated as new (used after dispatch,
    /// where the same error may be repeated). Call before `dispatch_playback`.
    pub(super) fn reset_status_toast_tracking(&mut self) {
        self.last_seen_status = None;
    }

    fn push_toast(&mut self, message: String, is_error: bool) {
        let message = shorten_toast(&message);
        push_toast_item(
            &mut self.toasts,
            &mut self.next_toast_id,
            &mut self.toast_overflow,
            message,
            is_error,
        );
    }

    pub(super) fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| toast.id != id);
        if self.toasts.is_empty() {
            self.toast_overflow = 0;
        }
        cx.notify();
    }

    pub(super) fn clear_toasts(&mut self, cx: &mut Context<Self>) {
        self.toasts.clear();
        self.toast_overflow = 0;
        cx.notify();
    }
}

fn shorten_toast(message: &str) -> String {
    let single_line = message.replace(['\r', '\n'], " ");
    if single_line.chars().count() > MAX_TOAST_CHARS {
        format!(
            "{}…",
            single_line
                .chars()
                .take(MAX_TOAST_CHARS)
                .collect::<String>()
        )
    } else {
        single_line
    }
}

fn push_toast_item(
    toasts: &mut Vec<ToastItem>,
    next_id: &mut u64,
    overflow: &mut u32,
    message: String,
    is_error: bool,
) {
    if let Some(existing) = toasts
        .iter_mut()
        .find(|toast| toast.message == message && toast.is_error == is_error)
    {
        existing.count = existing.count.saturating_add(1);
        return;
    }
    if toasts.len() >= MAX_TOASTS {
        toasts.remove(0);
        *overflow = overflow.saturating_add(1);
    }
    let id = *next_id;
    *next_id = next_id.wrapping_add(1);
    toasts.push(ToastItem {
        id,
        message,
        is_error,
        count: 1,
    });
}

/// Renders the top-right toast stack. `occlude` keeps toasts above page clicks.
pub(super) fn toast_host(
    theme: Theme,
    toasts: &[ToastItem],
    overflow: u32,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let mut stack = div()
        .id("toast-host")
        .absolute()
        .top(size_px(52.0))
        .right(space(SPACE_4))
        .w(size_px(360.0))
        .flex()
        .flex_col()
        .gap(space(SPACE_2))
        .occlude();

    if overflow > 0 {
        stack = stack.child(
            div()
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_muted())
                .child(format!("{}: {overflow}", i18n::TOAST_MORE())),
        );
    }
    if toasts.len() > 1 {
        stack = stack.child(
            div()
                .id("toast-clear-all")
                .self_end()
                .flex()
                .items_center()
                .px(space(SPACE_2))
                .py(space(SPACE_1))
                .rounded(radius(RADIUS_MD))
                .bg(theme.bg_tertiary())
                .text_size(font_size(FONT_CAPTION))
                .text_color(theme.text_secondary())
                .cursor_pointer()
                .hover(|style| style.opacity(0.9))
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.clear_toasts(cx);
                }))
                .child(i18n::TOAST_CLEAR_ALL()),
        );
    }

    for toast in toasts {
        let id = toast.id;
        let is_error = toast.is_error;
        let accent = if is_error {
            theme.error()
        } else {
            theme.accent()
        };
        let icon_name = if is_error {
            IconName::CircleAlert
        } else {
            IconName::Info
        };
        let text: SharedString = toast.message.clone().into();
        let mut card = div()
            .id(SharedString::from(format!("toast-{id}")))
            .flex()
            .items_start()
            .gap(space(SPACE_2))
            .px(space(SPACE_3))
            .py(space(SPACE_2))
            .rounded(radius(RADIUS_MD))
            .bg(theme.bg_secondary())
            .border_1()
            .border_color(if is_error {
                theme.error()
            } else {
                theme.border()
            })
            .child(icon(icon_name, accent, 18.0))
            .child(
                div()
                    .flex_1()
                    .min_w(size_px(0.0))
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_primary())
                    .child(text),
            );
        if toast.count > 1 {
            card = card.child(
                div()
                    .flex_none()
                    .px(space(SPACE_1))
                    .rounded(radius(RADIUS_MD))
                    .bg(theme.bg_tertiary())
                    .text_size(font_size(FONT_CAPTION))
                    .text_color(theme.text_secondary())
                    .child(format!("×{}", toast.count)),
            );
        }
        card = card.child(
            div()
                .id(SharedString::from(format!("toast-dismiss-{id}")))
                .aria_label(i18n::TIP_WINDOW_CLOSE())
                .focusable()
                .tab_stop(true)
                .focus_visible(|style| style.border_1().border_color(theme.accent()))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(size_px(24.0))
                .h(size_px(24.0))
                .rounded(radius(RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(theme.bg_tertiary()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.dismiss_toast(id, cx);
                }))
                .child(icon(IconName::X, theme.text_muted(), 14.0)),
        );
        stack = stack.child(card);
    }
    stack.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_coalesce_duplicate_errors_and_cap_visible_toasts() {
        let mut toasts = Vec::new();
        let mut next_id = 1;
        let mut overflow = 0;
        push_toast_item(
            &mut toasts,
            &mut next_id,
            &mut overflow,
            "error".into(),
            true,
        );
        push_toast_item(
            &mut toasts,
            &mut next_id,
            &mut overflow,
            "error".into(),
            true,
        );
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts[0].count, 2);

        for message in ["second", "third", "fourth"] {
            push_toast_item(
                &mut toasts,
                &mut next_id,
                &mut overflow,
                message.into(),
                true,
            );
        }
        assert_eq!(toasts.len(), MAX_TOASTS);
        assert_eq!(overflow, 1);
        assert_eq!(toasts[0].message, "second");
        assert_eq!(toasts[2].message, "fourth");

        push_toast_item(
            &mut toasts,
            &mut next_id,
            &mut overflow,
            "fourth".into(),
            true,
        );
        assert_eq!(toasts.len(), MAX_TOASTS);
        assert_eq!(toasts[2].count, 2);
    }

    #[test]
    fn should_truncate_long_toast_text() {
        let long = "x".repeat(MAX_TOAST_CHARS + 20);
        let shortened = shorten_toast(&long);
        assert_eq!(shortened.chars().count(), MAX_TOAST_CHARS + 1);
        assert!(shortened.ends_with('…'));
    }
}
