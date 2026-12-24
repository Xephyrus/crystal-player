//! GPUI render implementation for AppShell, kept separate from action logic.

use super::*;

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme;
        let current = self.state.current_section();
        let snapshot = self.state.playback_snapshot();
        let status_message = self.state.status_message().map(str::to_owned);
        let weak = cx.weak_entity();
        let url_draft = self.url_draft.clone();

        self.handle_video_target_result(cx);
        self.ensure_progress_pump(cx);
        // ensure_progress_pump builds another snapshot (which may poll a reply
        // that just arrived), so drain once more before syncing the host.
        self.handle_video_target_result(cx);
        self.sync_video_host(window, snapshot.has_video(), cx);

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
                let _ = weak.update(cx, |this, cx| {
                    this.apply_progress_bounds(bounds, cx);
                });
            }
        };
        let volume_bounds_cb = {
            let weak = weak.clone();
            move |bounds: Bounds<Pixels>, _window: &mut Window, cx: &mut gpui::App| {
                let _ = weak.update(cx, |this, cx| {
                    this.apply_volume_bounds(bounds, cx);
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
                                on_video_bounds: {
                                    let weak = weak.clone();
                                    Rc::new(
                                        move |bounds: Bounds<Pixels>,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.apply_video_bounds(bounds, cx);
                                            });
                                        },
                                    )
                                },
                                video_fallback: self.video_attach_latched_failure,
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
                    on_cancel_load: Rc::new(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.dispatch(PlaybackCommand::CancelLoad, cx);
                    })),
                },
            ))
    }
}
