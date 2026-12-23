//! Root GPUI view that hosts navigation, content, and playback controls.

use crate::components::navigation::{build_nav_item, sidebar};
use crate::components::player::playback_controls;
use crate::theme::Theme;
use crate::views::render_section;
use crystal_player_application::{AppState, NavigationSection, PlaybackCommand};
use gpui::{ClickEvent, Context, IntoElement, Render, Task, Window, div, prelude::*};
use std::time::Duration;
use tracing::warn;

/// Top-level Crystal Player shell.
pub struct AppShell {
    state: AppState,
    progress_pump_active: bool,
    _progress_task: Task<()>,
}

impl AppShell {
    /// Creates a shell with freshly initialized application state.
    pub fn new() -> Self {
        Self {
            state: AppState::new(),
            progress_pump_active: false,
            _progress_task: Task::ready(()),
        }
    }

    fn ensure_progress_pump(&mut self, cx: &mut Context<Self>) {
        if self.progress_pump_active || !self.state.playback_snapshot().is_playing() {
            return;
        }

        self.progress_pump_active = true;
        self._progress_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;

                let keep_going = this
                    .update(cx, |this, cx| {
                        let playing = this.state.playback_snapshot().is_playing();
                        if playing {
                            cx.notify();
                        } else {
                            this.progress_pump_active = false;
                        }
                        playing
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        });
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
        let status_message = self.state.status_message().map(str::to_owned);

        self.ensure_progress_pump(cx);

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
                status_message.as_deref(),
                cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if let Err(error) = this
                        .state
                        .dispatch_playback(PlaybackCommand::TogglePlayPause)
                    {
                        warn!(error = %error, "toggle play/pause failed");
                    }
                    this.ensure_progress_pump(cx);
                    cx.notify();
                }),
                cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if let Err(error) = this.state.dispatch_playback(PlaybackCommand::LoadDemo) {
                        warn!(error = %error, "load demo failed");
                    }
                    cx.notify();
                }),
            ))
    }
}
