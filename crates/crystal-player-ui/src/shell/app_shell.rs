//! Root GPUI view that hosts navigation, content, and playback controls.

use crate::components::navigation::{build_nav_item, sidebar};
use crate::components::player::playback_controls;
use crate::theme::Theme;
use crate::views::render_section;
use crystal_player_application::{AppState, NavigationSection, PlaybackCommand};
use gpui::{ClickEvent, Context, IntoElement, Render, Window, div, prelude::*};
use tracing::warn;

/// Top-level Crystal Player shell.
pub struct AppShell {
    state: AppState,
}

impl AppShell {
    /// Creates a shell with freshly initialized application state.
    pub fn new() -> Self {
        Self {
            state: AppState::new(),
        }
    }
}

impl Default for AppShell {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme;
        let current = self.state.current_section();
        let snapshot = self.state.playback_snapshot();

        let mut nav_items = Vec::new();
        for section in NavigationSection::all() {
            let is_active = section == current;
            nav_items.push(build_nav_item(
                section,
                is_active,
                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.state.navigate_to(section);
                    cx.notify();
                }),
            ));
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.bg_primary())
            .text_color(theme.text_primary())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(sidebar(current, nav_items))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .bg(theme.bg_primary())
                            .child(render_section(current)),
                    ),
            )
            .child(playback_controls(
                &snapshot,
                cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if let Err(error) = this
                        .state
                        .execute_playback(PlaybackCommand::TogglePlayPause)
                    {
                        warn!(error = %error, "toggle play/pause failed");
                    }
                    cx.notify();
                }),
                cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if let Err(error) = this.state.execute_playback(PlaybackCommand::LoadDemo) {
                        warn!(error = %error, "load demo failed");
                    }
                    cx.notify();
                }),
            ))
    }
}
