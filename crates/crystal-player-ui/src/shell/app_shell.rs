//! Root GPUI view that hosts navigation, content, and playback controls.

use crate::components::navigation::{build_nav_item, sidebar};
use crate::components::player::{PlaybackControlHandlers, playback_controls};
use crate::theme::Theme;
use crate::views::{ContentHandlers, render_section};
use crystal_player_application::{
    AppState, LibraryScanScope, NavigationSection, PlaybackCommand, resolve_cover_path,
};
use gpui::{
    Bounds, ClickEvent, Context, FocusHandle, Focusable, IntoElement, KeyBinding, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Point, Render,
    SharedString, Task, Window, div, prelude::*,
};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tracing::warn;

use super::shortcuts::{
    CycleSpeedBackward, CycleSpeedForward, PlayNext, PlayPrevious, SeekBackward, SeekForward,
    StopPlayback, ToggleFullscreen, ToggleMute, TogglePlayPause, VolumeDown, VolumeUp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackDrag {
    Progress,
    Volume,
}

/// Top-level Crystal Player shell.
pub struct AppShell {
    state: AppState,
    focus_handle: FocusHandle,
    url_draft: String,
    progress_pump_active: bool,
    _progress_task: Task<()>,
    _folder_pick_task: Task<()>,
    _file_pick_task: Task<()>,
    _cover_task: Task<()>,
    progress_bounds: Option<Bounds<Pixels>>,
    volume_bounds: Option<Bounds<Pixels>>,
    track_drag: Option<TrackDrag>,
    /// Last pointer position observed while the primary button was held.
    drag_last_position: Option<Point<Pixels>>,
    last_seek_at: Option<Instant>,
    /// Per-path cover results for this app session (`None` = known miss).
    cover_cache: HashMap<std::path::PathBuf, Option<std::path::PathBuf>>,
    /// Path whose cover resolve task is currently running.
    cover_in_flight: Option<std::path::PathBuf>,
}

impl AppShell {
    /// Creates a shell with freshly initialized application state.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            state: AppState::new(),
            focus_handle: cx.focus_handle(),
            url_draft: String::new(),
            progress_pump_active: false,
            _progress_task: Task::ready(()),
            _folder_pick_task: Task::ready(()),
            _file_pick_task: Task::ready(()),
            _cover_task: Task::ready(()),
            progress_bounds: None,
            volume_bounds: None,
            track_drag: None,
            drag_last_position: None,
            last_seek_at: None,
            cover_cache: HashMap::new(),
            cover_in_flight: None,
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
        if !snapshot.is_playing() && !snapshot.is_scanning && !snapshot.is_refreshing {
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
                        // Auto-advance happens inside playback_snapshot; re-arm
                        // cover resolve for the newly selected local file.
                        this.schedule_cover_resolve(cx);
                        let keep_going =
                            snapshot.is_playing() || snapshot.is_scanning || snapshot.is_refreshing;
                        if !keep_going {
                            this.progress_pump_active = false;
                        }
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
        self.dispatch_inner(command, true, cx);
    }

    /// Seek / volume scrub: skip cover scheduling and heavy side effects.
    fn dispatch_scrub(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        self.dispatch_inner(command, false, cx);
    }

    fn dispatch_inner(
        &mut self,
        command: PlaybackCommand,
        resolve_cover: bool,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.state.dispatch_playback(command) {
            warn!(error = %error, "playback command failed");
        }
        self.ensure_progress_pump(cx);
        if resolve_cover {
            self.schedule_cover_resolve(cx);
        }
        cx.notify();
    }

    fn schedule_cover_resolve(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.state.playing_file_path() else {
            return;
        };
        if self.state.playing_has_thumbnail() {
            return;
        }
        if self.cover_in_flight.as_ref() == Some(&path) {
            return;
        }
        if let Some(cached) = self.cover_cache.get(&path).cloned() {
            if cached.is_some() {
                // A previous play of the same path resolved this cover; the
                // fresh MediaItem loses its thumbnail, so re-apply it here.
                self.state.set_playing_thumbnail(cached);
            }
            return;
        }
        // Mark before spawn so scrub/dispatch storms do not re-enter lofty.
        self.cover_in_flight = Some(path.clone());
        self._cover_task = cx.spawn(async move |this, cx| {
            let path_for_work = path.clone();
            let thumbnail = cx
                .background_executor()
                .spawn(async move { resolve_cover_path(&path_for_work) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.cover_cache.insert(path.clone(), thumbnail.clone());
                if this.cover_in_flight.as_ref() == Some(&path) {
                    this.cover_in_flight = None;
                }
                if this.state.playing_file_path().as_ref() == Some(&path) {
                    this.state.set_playing_thumbnail(thumbnail);
                    cx.notify();
                }
            });
        });
    }

    fn seek_from_position(
        &mut self,
        bounds: Option<Bounds<Pixels>>,
        position: Point<Pixels>,
        throttle: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = bounds else {
            return;
        };
        let Some(duration) = self.state.engine_duration() else {
            return;
        };
        if throttle
            && self
                .last_seek_at
                .is_some_and(|at| at.elapsed() < Duration::from_millis(80))
        {
            return;
        }
        let ratio = track_ratio(bounds, position);
        let target = Duration::from_secs_f64(duration.as_secs_f64() * f64::from(ratio));
        self.last_seek_at = Some(Instant::now());
        self.dispatch_scrub(PlaybackCommand::Seek(target), cx);
    }

    fn volume_from_position(
        &mut self,
        bounds: Option<Bounds<Pixels>>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = bounds else {
            return;
        };
        let volume = track_ratio(bounds, position);
        self.dispatch_scrub(PlaybackCommand::SetVolume(volume), cx);
    }

    fn begin_open_files(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from("Open audio files")),
        });
        self._file_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok(Ok(Some(paths))) => {
                    this.dispatch(PlaybackCommand::OpenPaths(paths), cx);
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.state
                        .set_library_message(format!("File picker failed: {error}"));
                    cx.notify();
                }
                Err(_canceled) => {}
            });
        });
    }

    fn begin_choose_folder(&mut self, cx: &mut Context<Self>) {
        if this_is_scanning(&mut self.state) {
            self.state
                .set_library_message("A library scan is already running.");
            cx.notify();
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from("Choose a folder to scan")),
        });
        self._folder_pick_task = cx.spawn(async move |this, cx| {
            let outcome = receiver.await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.dispatch(
                            PlaybackCommand::ScanLibrary(LibraryScanScope::Folder(path)),
                            cx,
                        );
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    this.state
                        .set_library_message(format!("Folder picker failed: {error}"));
                    cx.notify();
                }
                Err(_canceled) => {}
            });
        });
    }
}

fn this_is_scanning(state: &mut AppState) -> bool {
    state.playback_snapshot().is_scanning
}

fn track_ratio(bounds: Bounds<Pixels>, position: Point<Pixels>) -> f32 {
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
        let url_draft = self.url_draft.clone();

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
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                // Drag can end outside the window (no mouse-up). Finish at the
                // last position seen while the button was held — never at this
                // later hover position — and clear the drag.
                if event.pressed_button != Some(MouseButton::Left) {
                    if let Some(drag) = this.track_drag.take() {
                        if let Some(position) = this.drag_last_position.take() {
                            match drag {
                                TrackDrag::Progress => {
                                    this.seek_from_position(
                                        this.progress_bounds,
                                        position,
                                        false,
                                        cx,
                                    );
                                }
                                TrackDrag::Volume => {
                                    this.volume_from_position(this.volume_bounds, position, cx);
                                }
                            }
                        }
                    }
                    return;
                }
                match this.track_drag {
                    Some(TrackDrag::Progress) => {
                        this.drag_last_position = Some(event.position);
                        this.seek_from_position(this.progress_bounds, event.position, true, cx);
                    }
                    Some(TrackDrag::Volume) => {
                        this.drag_last_position = Some(event.position);
                        this.volume_from_position(this.volume_bounds, event.position, cx);
                    }
                    None => {}
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    let drag = this.track_drag.take();
                    this.drag_last_position = None;
                    match drag {
                        Some(TrackDrag::Progress) => {
                            this.seek_from_position(
                                this.progress_bounds,
                                event.position,
                                false,
                                cx,
                            );
                        }
                        Some(TrackDrag::Volume) => {
                            this.volume_from_position(this.volume_bounds, event.position, cx);
                        }
                        None => {}
                    }
                }),
            )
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
                                                    this.begin_choose_folder(cx);
                                                });
                                            },
                                        )
                                },
                                on_open_files: {
                                    let weak = weak.clone();
                                    Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.begin_open_files(cx);
                                                });
                                            },
                                        )
                                },
                                on_paste_url: {
                                    let weak = weak.clone();
                                    Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let text = app
                                                    .read_from_clipboard()
                                                    .and_then(|item| item.text())
                                                    .unwrap_or_default();
                                                let _ = weak.update(app, |this, cx| {
                                                    let trimmed = text.trim();
                                                    if trimmed.is_empty() {
                                                        this.state.set_library_message(
                                                            "Clipboard does not contain text."
                                                                .to_owned(),
                                                        );
                                                    } else {
                                                        this.url_draft = trimmed.to_owned();
                                                        this.state.set_library_message(
                                                            "URL pasted — click Play Stream."
                                                                .to_owned(),
                                                        );
                                                    }
                                                    cx.notify();
                                                });
                                            },
                                        )
                                },
                                on_play_url: {
                                    let weak = weak.clone();
                                    Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    let url = this.url_draft.clone();
                                                    this.dispatch(
                                                        PlaybackCommand::OpenUrl(url),
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                },
                                url_draft,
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
                        this.track_drag = Some(TrackDrag::Progress);
                        this.drag_last_position = Some(event.position);
                        this.seek_from_position(this.progress_bounds, event.position, false, cx);
                    }),
                    on_volume_track_down: cx.listener(
                        |this, event: &MouseDownEvent, _window, cx| {
                            this.track_drag = Some(TrackDrag::Volume);
                            this.drag_last_position = Some(event.position);
                            this.volume_from_position(this.volume_bounds, event.position, cx);
                        },
                    ),
                    on_progress_bounds: progress_bounds_cb,
                    on_volume_bounds: volume_bounds_cb,
                },
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::track_ratio;
    use gpui::{bounds, point, px, size};

    #[test]
    fn should_compute_track_ratio_from_pointer() {
        let track = bounds(point(px(10.0), px(0.0)), size(px(100.0), px(10.0)));
        assert!((track_ratio(track, point(px(10.0), px(0.0))) - 0.0).abs() < 0.001);
        assert!((track_ratio(track, point(px(60.0), px(0.0))) - 0.5).abs() < 0.001);
        assert!((track_ratio(track, point(px(110.0), px(0.0))) - 1.0).abs() < 0.001);
        assert!((track_ratio(track, point(px(0.0), px(0.0))) - 0.0).abs() < 0.001);
    }
}
