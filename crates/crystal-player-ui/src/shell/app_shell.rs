//! Root GPUI view that hosts navigation, content, and playback controls.

use crate::components::navigation::{build_nav_item, sidebar};
use crate::components::player::{PlaybackControlHandlers, playback_controls};
use crate::theme::Theme;
use crate::views::{ContentHandlers, render_section};
use crystal_player_application::{AppState, LibraryScanScope, NavigationSection, PlaybackCommand};
use gpui::{
    Bounds, ClickEvent, Context, FocusHandle, Focusable, IntoElement, KeyBinding, MouseDownEvent,
    PathPromptOptions, Pixels, Render, SharedString, Task, Window, div, prelude::*,
};
use std::rc::Rc;
use std::time::Duration;
use tracing::warn;

use super::shortcuts::{
    CycleSpeedBackward, CycleSpeedForward, PlayNext, PlayPrevious, SeekBackward, SeekForward,
    StopPlayback, ToggleFullscreen, ToggleMute, TogglePlayPause, VolumeDown, VolumeUp,
};

/// Top-level Crystal Player shell.
pub struct AppShell {
    state: AppState,
    focus_handle: FocusHandle,
    progress_pump_active: bool,
    _progress_task: Task<()>,
    _folder_pick_task: Task<()>,
    progress_bounds: Option<Bounds<Pixels>>,
    volume_bounds: Option<Bounds<Pixels>>,
}

impl AppShell {
    /// Creates a shell with freshly initialized application state.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            state: AppState::new(),
            focus_handle: cx.focus_handle(),
            progress_pump_active: false,
            _progress_task: Task::ready(()),
            _folder_pick_task: Task::ready(()),
            progress_bounds: None,
            volume_bounds: None,
        }
    }

    /// Registers global playback keybindings on the application.
    pub fn bind_keys(cx: &mut gpui::App) {
        cx.bind_keys([
            KeyBinding::new("space", TogglePlayPause, None),
            KeyBinding::new("left", SeekBackward, None),
            KeyBinding::new("right", SeekForward, None),
            KeyBinding::new("up", VolumeUp, None),
            KeyBinding::new("down", VolumeDown, None),
            KeyBinding::new("m", ToggleMute, None),
            KeyBinding::new("s", StopPlayback, None),
            KeyBinding::new("n", PlayNext, None),
            KeyBinding::new("p", PlayPrevious, None),
            KeyBinding::new("f", ToggleFullscreen, None),
            KeyBinding::new("]", CycleSpeedForward, None),
            KeyBinding::new("[", CycleSpeedBackward, None),
        ]);
    }

    fn ensure_progress_pump(&mut self, cx: &mut Context<Self>) {
        if self.progress_pump_active {
            return;
        }
        let snapshot = self.state.playback_snapshot();
        if !snapshot.is_playing() && !snapshot.is_scanning {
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
                        let snapshot = this.state.playback_snapshot();
                        let keep_going = snapshot.is_playing() || snapshot.is_scanning;
                        if !keep_going {
                            this.progress_pump_active = false;
                        }
                        // Notify on the final tick as well: leaving Playing (for
                        // example at the end of the last queued track) or the
                        // end of a library scan must repaint the snapshot.
                        cx.notify();
                        keep_going
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        });
    }

    fn dispatch(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        if let Err(error) = self.state.dispatch_playback(command) {
            warn!(error = %error, "playback command failed");
        }
        self.ensure_progress_pump(cx);
        cx.notify();
    }

    fn seek_from_track(
        &mut self,
        bounds: Option<Bounds<Pixels>>,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = bounds else {
            return;
        };
        let Some(duration) = self.state.engine_duration() else {
            return;
        };
        let ratio = track_ratio(bounds, event.position);
        let position = Duration::from_secs_f64(duration.as_secs_f64() * f64::from(ratio));
        self.dispatch(PlaybackCommand::Seek(position), cx);
    }

    fn volume_from_track(
        &mut self,
        bounds: Option<Bounds<Pixels>>,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = bounds else {
            return;
        };
        let volume = track_ratio(bounds, event.position);
        self.dispatch(PlaybackCommand::SetVolume(volume), cx);
    }
}

fn track_ratio(bounds: Bounds<Pixels>, position: gpui::Point<Pixels>) -> f32 {
    let width: f32 = bounds.size.width.into();
    if width <= f32::EPSILON {
        return 0.0;
    }
    let x: f32 = (position.x - bounds.origin.x).into();
    (x / width).clamp(0.0, 1.0)
}

impl Focusable for AppShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme;
        let current = self.state.current_section();
        let snapshot = self.state.playback_snapshot();
        let status_message = self.state.status_message().map(str::to_owned);
        let weak = cx.weak_entity();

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

        let progress_bounds_cb = {
            let weak = weak.clone();
            move |bounds: Bounds<Pixels>, _window: &mut Window, cx: &mut gpui::App| {
                let _ = weak.update(cx, |this, _cx| {
                    this.progress_bounds = Some(bounds);
                });
            }
        };
        let volume_bounds_cb = {
            let weak = weak.clone();
            move |bounds: Bounds<Pixels>, _window: &mut Window, cx: &mut gpui::App| {
                let _ = weak.update(cx, |this, _cx| {
                    this.volume_bounds = Some(bounds);
                });
            }
        };

        div()
            .track_focus(&self.focus_handle)
            .size_full()
            .on_action(cx.listener(|this, _: &TogglePlayPause, _window, cx| {
                this.dispatch(PlaybackCommand::TogglePlayPause, cx);
            }))
            .on_action(cx.listener(|this, _: &SeekBackward, _window, cx| {
                this.dispatch(PlaybackCommand::SeekBy(-10), cx);
            }))
            .on_action(cx.listener(|this, _: &SeekForward, _window, cx| {
                this.dispatch(PlaybackCommand::SeekBy(10), cx);
            }))
            .on_action(cx.listener(|this, _: &VolumeUp, _window, cx| {
                this.dispatch(PlaybackCommand::AdjustVolume(0.05), cx);
            }))
            .on_action(cx.listener(|this, _: &VolumeDown, _window, cx| {
                this.dispatch(PlaybackCommand::AdjustVolume(-0.05), cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleMute, _window, cx| {
                this.dispatch(PlaybackCommand::ToggleMute, cx);
            }))
            .on_action(cx.listener(|this, _: &StopPlayback, _window, cx| {
                this.dispatch(PlaybackCommand::Stop, cx);
            }))
            .on_action(cx.listener(|this, _: &PlayNext, _window, cx| {
                this.dispatch(PlaybackCommand::PlayNext, cx);
            }))
            .on_action(cx.listener(|this, _: &PlayPrevious, _window, cx| {
                this.dispatch(PlaybackCommand::PlayPrevious, cx);
            }))
            .on_action(cx.listener(|_this, _: &ToggleFullscreen, window, _cx| {
                window.toggle_fullscreen();
            }))
            .on_action(cx.listener(|this, _: &CycleSpeedForward, _window, cx| {
                this.dispatch(PlaybackCommand::CycleSpeedForward, cx);
            }))
            .on_action(cx.listener(|this, _: &CycleSpeedBackward, _window, cx| {
                this.dispatch(PlaybackCommand::CycleSpeedBackward, cx);
            }))
            .flex()
            .flex_col()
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
                            .child(render_section(
                            current,
                            &snapshot,
                            ContentHandlers {
                                on_queue_select: {
                                    let weak = weak.clone();
                                    move |index: usize,
                                          _event: &ClickEvent,
                                          _window: &mut Window,
                                          app: &mut gpui::App| {
                                        let _ = weak.update(app, |this, cx| {
                                            this.dispatch(
                                                PlaybackCommand::PlayQueueIndex(index),
                                                cx,
                                            );
                                        });
                                    }
                                },
                                on_clear_queue: {
                                    let weak = weak.clone();
                                    move |_event: &ClickEvent,
                                          _window: &mut Window,
                                          app: &mut gpui::App| {
                                        let _ = weak.update(app, |this, cx| {
                                            this.dispatch(PlaybackCommand::ClearQueue, cx);
                                        });
                                    }
                                },
                                on_toggle_fullscreen:
                                    |_event: &ClickEvent,
                                     window: &mut Window,
                                     _cx: &mut gpui::App| {
                                        window.toggle_fullscreen();
                                    },
                                on_scan_music: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(
                                                    PlaybackCommand::ScanLibrary(
                                                        LibraryScanScope::MusicFolder,
                                                    ),
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                },
                                on_scan_demo: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(
                                                    PlaybackCommand::ScanLibrary(
                                                        LibraryScanScope::DemoFolder,
                                                    ),
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                },
                                on_choose_folder: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                if this.state.playback_snapshot().is_scanning {
                                                    this.state.set_library_message(
                                                        "A library scan is already running.",
                                                    );
                                                    cx.notify();
                                                    return;
                                                }
                                                let receiver = cx.prompt_for_paths(
                                                    PathPromptOptions {
                                                        files: false,
                                                        directories: true,
                                                        multiple: false,
                                                        prompt: Some(SharedString::from(
                                                            "Choose a folder to scan",
                                                        )),
                                                    },
                                                );
                                                this._folder_pick_task =
                                                    cx.spawn(async move |this, cx| {
                                                        let outcome = receiver.await;
                                                        let _ = this.update(cx, |this, cx| {
                                                            match outcome {
                                                                Ok(Ok(Some(paths))) => {
                                                                    if let Some(path) =
                                                                        paths.into_iter().next()
                                                                    {
                                                                        this.dispatch(
                                                                            PlaybackCommand::ScanLibrary(
                                                                                LibraryScanScope::Folder(
                                                                                    path,
                                                                                ),
                                                                            ),
                                                                            cx,
                                                                        );
                                                                    }
                                                                }
                                                                Ok(Ok(None)) => {}
                                                                Ok(Err(error)) => {
                                                                    this.state.set_library_message(
                                                                        format!(
                                                                            "Folder picker failed: {error}"
                                                                        ),
                                                                    );
                                                                    cx.notify();
                                                                }
                                                                Err(_canceled) => {}
                                                            }
                                                        });
                                                    });
                                            });
                                        },
                                    )
                                },
                                on_play_library: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |id: i64,
                                              _event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(
                                                    PlaybackCommand::PlayLibraryItem(id),
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                },
                                on_play_history: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |id: i64,
                                              _event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(
                                                    PlaybackCommand::PlayHistoryItem(id),
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                },
                                on_toggle_favorite: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |id: i64,
                                              _event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(
                                                    PlaybackCommand::ToggleFavorite(id),
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                },
                            },
                        )),
                    ),
            )
            .child(playback_controls(
                &snapshot,
                status_message.as_deref(),
                PlaybackControlHandlers {
                    on_toggle: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::TogglePlayPause, cx);
                    }),
                    on_stop: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::Stop, cx);
                    }),
                    on_load_demo: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::LoadDemo, cx);
                    }),
                    on_previous: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::PlayPrevious, cx);
                    }),
                    on_next: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::PlayNext, cx);
                    }),
                    on_seek_back: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::SeekBy(-10), cx);
                    }),
                    on_seek_forward: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::SeekBy(10), cx);
                    }),
                    on_toggle_mute: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::ToggleMute, cx);
                    }),
                    on_volume_down: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::AdjustVolume(-0.05), cx);
                    }),
                    on_volume_up: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::AdjustVolume(0.05), cx);
                    }),
                    on_cycle_speed: cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::CycleSpeedForward, cx);
                    }),
                    on_progress_down: cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                        this.seek_from_track(this.progress_bounds, event, cx);
                    }),
                    on_volume_track_down: cx.listener(
                        |this, event: &MouseDownEvent, _window, cx| {
                            this.volume_from_track(this.volume_bounds, event, cx);
                        },
                    ),
                    on_progress_bounds: progress_bounds_cb,
                    on_volume_bounds: volume_bounds_cb,
                },
            ))
    }
}
