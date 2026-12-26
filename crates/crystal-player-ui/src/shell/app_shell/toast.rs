//! Floating status/error toasts for AppShell.

use super::*;
use crate::components::icons::{IconName, icon};
use crate::i18n;
use crate::theme::{
    CONTROL_ICON_SIZE, FONT_CAPTION, ICON_SM, QUEUE_PANEL_MAX_W, RADIUS_MD, SEARCH_CLEAR_HIT,
    SPACE_1, SPACE_2, SPACE_3, SPACE_4, TOAST_TOP, Theme, font_size, radius, size_px, space,
};
use gpui::{AnyElement, IntoElement, StatefulInteractiveElement, canvas, div};
use std::time::{Duration, Instant};

const MAX_TOASTS: usize = 3;
const MAX_TOAST_CHARS: usize = 280;
/// On-screen lifetime for informational status toasts; error toasts stay until dismissed.
const TOAST_TTL: Duration = Duration::from_secs(3);

impl AppShell {
    /// Pulls a changed AppState status into the floating toast list.
    pub(super) fn sync_status_toast(&mut self, cx: &mut Context<Self>) {
        let current = self.state.status_message().map(str::to_owned);
        if current == self.last_seen_status {
            return;
        }
        self.last_seen_status = current.clone();
        if let Some(message) = current {
            self.push_toast(message, self.state.status_is_error(), cx);
        }
    }

    /// Forces the next status read to be treated as new (used after dispatch,
    /// where the same error may be repeated). Call before `dispatch_playback`.
    pub(super) fn reset_status_toast_tracking(&mut self) {
        self.last_seen_status = None;
    }

    fn push_toast(&mut self, message: String, is_error: bool, cx: &mut Context<Self>) {
        let message = shorten_toast(&message);
        push_toast_item(
            &mut self.toasts,
            &mut self.next_toast_id,
            &mut self.toast_overflow,
            message,
            is_error,
        );
        self.arm_toast_dismiss(cx);
    }

    /// Starts / refreshes the auto-dismiss timer for the current toast set.
    fn arm_toast_dismiss(&mut self, cx: &mut Context<Self>) {
        self.expire_toasts();
        let Some(next_due) = self
            .toasts
            .iter()
            .filter(|toast| !toast.is_error)
            .map(|toast| TOAST_TTL.saturating_sub(toast.created_at.elapsed()))
            .min()
        else {
            self._toast_dismiss_task = Task::ready(());
            return;
        };
        self._toast_dismiss_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(next_due).await;
            let _ = this.update(cx, |this, cx| {
                this.expire_toasts();
                if !this.toasts.is_empty() {
                    this.arm_toast_dismiss(cx);
                }
                cx.notify();
            });
        });
    }

    fn expire_toasts(&mut self) {
        self.toasts
            .retain(|toast| toast.is_error || toast.created_at.elapsed() < TOAST_TTL);
        if self.toasts.is_empty() {
            self.toast_overflow = 0;
            self.toast_bounds = None;
        }
    }

    pub(super) fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| toast.id != id);
        if self.toasts.is_empty() {
            self.toast_overflow = 0;
            self.toast_bounds = None;
            self._toast_dismiss_task = Task::ready(());
        } else {
            self.arm_toast_dismiss(cx);
        }
        cx.notify();
    }

    pub(super) fn clear_toasts(&mut self, cx: &mut Context<Self>) {
        self.toasts.clear();
        self.toast_overflow = 0;
        self.toast_bounds = None;
        self._toast_dismiss_task = Task::ready(());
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
        // Fresh sighting — restart the TTL so the stack stays readable.
        existing.created_at = Instant::now();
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
        created_at: Instant::now(),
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
        .top(size_px(TOAST_TOP))
        .right(space(SPACE_4))
        .w(size_px(QUEUE_PANEL_MAX_W))
        .flex()
        .flex_col()
        .gap(space(SPACE_2))
        .occlude();
    let weak = cx.weak_entity();
    let measure_bounds = canvas(
        move |bounds, _window, app| {
            let _ = weak.update(app, |this, cx| {
                if this.toast_bounds != Some(bounds) {
                    this.toast_bounds = Some(bounds);
                    cx.notify();
                }
            });
        },
        |_bounds, (), _window, _cx| {},
    )
    .absolute()
    .size_full()
    .into_any_element();
    stack = stack.child(measure_bounds);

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
            .child(icon(icon_name, accent, CONTROL_ICON_SIZE))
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
                // Reserve a transparent border so focus_visible only recolors.
                .border_1()
                .border_color(gpui::rgba(0x0000_0000))
                .focus_visible(|style| style.border_color(theme.accent()))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(size_px(SEARCH_CLEAR_HIT))
                .h(size_px(SEARCH_CLEAR_HIT))
                .rounded(radius(RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(theme.bg_tertiary()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.dismiss_toast(id, cx);
                }))
                .child(icon(IconName::X, theme.text_muted(), ICON_SM)),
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
