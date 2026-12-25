//! GPUI render implementation for AppShell, kept separate from action logic.

use super::*;
use crate::i18n;
use crate::shell::shortcuts::{
    CycleSpeedBackward, CycleSpeedForward, ExitFullscreen, GoFavorites, GoHistory, GoHome,
    GoLibrary, GoPlayer, GoPlaylist, GoSettings, PlayNext, PlayPrevious, SeekBackward, SeekForward,
    StopPlayback, ToggleFullscreen, ToggleMute, TogglePlayPause, VolumeDown, VolumeUp,
};
use crate::theme::size_px;

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.state.playback_snapshot();
        self.sync_status_toast();
        if self.library_search_active && !self.focus_handle.is_focused(window) {
            self.blur_library_search(window);
        }
        i18n::set_locale(snapshot.settings.locale);
        Theme::install(super::chrome::resolve_appearance(
            snapshot.settings.appearance,
            window.appearance(),
        ));

        let theme = Theme::current();
        let toast_layer = if self.toasts.is_empty() {
            None
        } else {
            Some(super::toast::toast_host(
                theme,
                &self.toasts,
                self.toast_overflow,
                cx,
            ))
        };
        let current = self.state.current_section();
        let status_message = self.state.status_message().map(str::to_owned);
        let weak = cx.weak_entity();
        let url_draft = self.url_draft.clone();
        let search_input = super::search_input::library_search_canvas(
            cx.entity(),
            self.focus_handle.clone(),
            theme,
            i18n::LIBRARY_SEARCH_PLACEHOLDER().into(),
        )
        .into_any_element();
        let show_bottom_bar = current != NavigationSection::Player;
        let is_maximized = window.is_maximized();
        let is_fullscreen = window.is_fullscreen();
        let search_typing = self.is_library_search_typing();

        self.note_window_geometry(window, cx);
        if is_fullscreen {
            self.update_immersive_chrome_hotzone(window.mouse_position(), true, cx);
        }
        self.handle_video_target_result(cx);
        self.ensure_progress_pump(cx);
        // ensure_progress_pump builds another snapshot (which may poll a reply
        // that just arrived), so drain once more before syncing the host.
        self.handle_video_target_result(cx);
        self.sync_video_host(window, snapshot.has_video(), snapshot.is_load_pending, cx);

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
            Rc::new(
                move |bounds: Bounds<Pixels>, _window: &mut Window, cx: &mut gpui::App| {
                    let _ = weak.update(cx, |this, cx| {
                        this.apply_progress_bounds(bounds, cx);
                    });
                },
            )
        };
        let volume_bounds_cb = {
            let weak = weak.clone();
            Rc::new(
                move |bounds: Bounds<Pixels>, _window: &mut Window, cx: &mut gpui::App| {
                    let _ = weak.update(cx, |this, cx| {
                        this.apply_volume_bounds(bounds, cx);
                    });
                },
            )
        };

        let transport = PlaybackControlHandlers {
            on_toggle: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::TogglePlayPause, cx);
                        });
                    },
                )
            },
            on_stop: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::Stop, cx);
                        });
                    },
                )
            },
            on_load_demo: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::LoadDemo, cx);
                        });
                    },
                )
            },
            on_previous: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::PlayPrevious, cx);
                        });
                    },
                )
            },
            on_next: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::PlayNext, cx);
                        });
                    },
                )
            },
            on_seek_back: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::SeekBy(-10), cx);
                        });
                    },
                )
            },
            on_seek_forward: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::SeekBy(10), cx);
                        });
                    },
                )
            },
            on_toggle_mute: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::ToggleMute, cx);
                        });
                    },
                )
            },
            on_volume_down: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::AdjustVolume(-0.05), cx);
                        });
                    },
                )
            },
            on_volume_up: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::AdjustVolume(0.05), cx);
                        });
                    },
                )
            },
            on_cycle_speed: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::CycleSpeedForward, cx);
                        });
                    },
                )
            },
            on_progress_down: {
                let weak = weak.clone();
                Rc::new(
                    move |event: &MouseDownEvent, _window: &mut Window, app: &mut gpui::App| {
                        let position = event.position;
                        let _ = weak.update(app, |this, cx| {
                            this.track_drag = Some(TrackDrag::Progress);
                            this.drag_last_position = Some(position);
                            this.seek_from_position(this.progress_bounds, position, false, cx);
                        });
                    },
                )
            },
            on_volume_track_down: {
                let weak = weak.clone();
                Rc::new(
                    move |event: &MouseDownEvent, _window: &mut Window, app: &mut gpui::App| {
                        let position = event.position;
                        let _ = weak.update(app, |this, cx| {
                            this.track_drag = Some(TrackDrag::Volume);
                            this.drag_last_position = Some(position);
                            this.volume_from_position(this.volume_bounds, position, cx);
                        });
                    },
                )
            },
            on_progress_bounds: progress_bounds_cb,
            on_volume_bounds: volume_bounds_cb,
            on_cancel_load: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::CancelLoad, cx);
                        });
                    },
                )
            },
        };

        div()
            .track_focus(&self.focus_handle)
            .key_context(if search_typing {
                "CrystalPlayerSearch"
            } else {
                "CrystalPlayerShell"
            })
            .on_key_down(cx.listener(
                |this, event: &KeyDownEvent, window, cx| {
                    this.handle_library_search_key(event, window, cx);
                },
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _event: &MouseDownEvent, window, cx| {
                    if this.library_search_active {
                        this.finish_library_search_input(window, cx);
                    }
                }),
            )
            .on_drop(cx.listener(
                |this, paths: &ExternalPaths, _window, cx| {
                    this.open_dropped_files(paths, cx);
                },
            ))
            .size_full()
            .relative()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.update_immersive_chrome_hotzone(
                    event.position,
                    window.is_fullscreen(),
                    cx,
                );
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
            .on_action(cx.listener(|this, _: &ToggleFullscreen, window, cx| {
                // Immersive chrome only makes sense on Player — jump there first.
                this.state.navigate_to(NavigationSection::Player);
                window.toggle_fullscreen();
                cx.focus_self(window);
                cx.notify();
            }))
            .on_action(cx.listener(|_this, _: &ExitFullscreen, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                    cx.focus_self(window);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &CycleSpeedForward, _window, cx| {
                this.dispatch(PlaybackCommand::CycleSpeedForward, cx);
            }))
            .on_action(cx.listener(|this, _: &CycleSpeedBackward, _window, cx| {
                this.dispatch(PlaybackCommand::CycleSpeedBackward, cx);
            }))
            .on_action(cx.listener(|this, _: &CycleAudioTrack, _window, cx| {
                this.cycle_audio_track(cx);
            }))
            .on_action(cx.listener(|this, _: &CycleSubtitleTrack, _window, cx| {
                this.cycle_subtitle_track(cx);
            }))
            .on_action(cx.listener(|this, _: &GoHome, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.state.navigate_to(NavigationSection::Home);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoPlayer, _window, cx| {
                this.state.navigate_to(NavigationSection::Player);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoLibrary, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.state.navigate_to(NavigationSection::Library);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoPlaylist, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.state.navigate_to(NavigationSection::Playlist);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoHistory, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.state.navigate_to(NavigationSection::History);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoFavorites, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.state.navigate_to(NavigationSection::Favorites);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoSettings, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.state.navigate_to(NavigationSection::Settings);
                cx.notify();
            }))
            .flex()
            .flex_col()
            .bg(theme.bg_primary())
            .text_color(theme.text_primary())
            .when(!is_fullscreen, |root| {
                root.child(super::chrome::title_bar_strip(theme, is_maximized))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(size_px(0.0))
                    .when(!is_fullscreen, |row| row.child(sidebar(current, nav_items)))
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
                                    on_select_queue_lane: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |lane: QueueLane,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::SelectQueueLane(lane),
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_queue_remove: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |index: usize,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::RemoveQueueIndex(index),
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_queue_move: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |from: usize,
                                                  to: usize,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::MoveQueueIndex { from, to },
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_queue_play_next: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |index: usize,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::PlayQueueIndexNext(index),
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_add_library_to_queue: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |id: i64,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::QueueLibraryItem {
                                                            id,
                                                            play_next: false,
                                                        },
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_play_next_library: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |id: i64,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::QueueLibraryItem {
                                                            id,
                                                            play_next: true,
                                                        },
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_add_history_to_queue: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |id: i64,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::QueueHistoryItem {
                                                            id,
                                                            play_next: false,
                                                        },
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_play_next_history: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |id: i64,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::QueueHistoryItem {
                                                            id,
                                                            play_next: true,
                                                        },
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    library_query: self.library_query.clone(),
                                    library_search_active: self.library_search_active,
                                    library_sort: self.library_sort,
                                    library_filter: self.library_filter,
                                    on_library_search: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.begin_library_search(window, cx);
                                                });
                                            },
                                        )
                                    },
                                    on_library_clear_search: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.clear_library_search(cx);
                                                });
                                            },
                                        )
                                    },
                                    on_library_sort_cycle: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.cycle_library_sort(cx);
                                                });
                                            },
                                        )
                                    },
                                    on_library_filter_all: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.set_library_filter(
                                                        LibraryFilter::All,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_library_filter_favorites: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.set_library_filter(
                                                        LibraryFilter::Favorites,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_cancel_scan: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(
                                                        PlaybackCommand::CancelLibraryScan,
                                                        cx,
                                                    );
                                                });
                                            },
                                        )
                                    },
                                    on_add_subtitle_file: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.begin_add_subtitle_file(cx);
                                                });
                                            },
                                        )
                                    },
                                    on_copy_diagnostics: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |_event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let text = crystal_player_application::diagnostics::app_diagnostics()
                                                    .as_text();
                                                app.write_to_clipboard(
                                                    gpui::ClipboardItem::new_string(text),
                                                );
                                                let _ = weak.update(app, |this, cx| {
                                                    this.state.set_status_message(
                                                        crate::i18n::DIAGNOSTICS_COPIED(),
                                                    );
                                                    cx.notify();
                                                });
                                            },
                                        )
                                    },
                                    on_open_data_dir: Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            if let Some(dir) = crystal_player_application::diagnostics::app_data_directory() {
                                                app.reveal_path(&dir);
                                            }
                                        },
                                    ),
                                    on_toggle_fullscreen: {
                                        let weak = weak.clone();
                                        move |_event: &ClickEvent,
                                          window: &mut Window,
                                          app: &mut gpui::App| {
                                        let _ = weak.update(app, |this, cx| {
                                            this.state.navigate_to(NavigationSection::Player);
                                            window.toggle_fullscreen();
                                            cx.focus_self(window);
                                            cx.notify();
                                        });
                                    }
                                    },
                                    is_fullscreen,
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
                                    video_settling: self.video_geometry_settle > 0,
                                    immersive_chrome_active: self.immersive_chrome_active(),
                                    immersive_chrome_progress: self.immersive_chrome_progress,
                                    on_toggle_play: transport.on_toggle.clone(),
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
                                                            crate::i18n::clipboard_no_text(),
                                                        );
                                                    } else {
                                                        this.url_draft = trimmed.to_owned();
                                                        this.state.set_library_message(
                                                            crate::i18n::url_pasted(),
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
                                    search_input,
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
                                      on_reveal_library: {
                                          let weak = weak.clone();
                                          Rc::new(
                                              move |id: i64,
                                                    _event: &ClickEvent,
                                                    _window: &mut Window,
                                                    app: &mut gpui::App| {
                                                  let path = weak
                                                      .update(app, |this, _| {
                                                          this.state.library_source_path(id)
                                                      })
                                                      .ok()
                                                      .flatten();
                                                  let Some(path) = path else {
                                                      return;
                                                  };
                                                  if path.exists() {
                                                      app.reveal_path(&path);
                                                  } else {
                                                      let _ = weak.update(app, |this, cx| {
                                                          if this
                                                              .state
                                                              .discard_missing_library_item(id)
                                                          {
                                                              this.reset_status_toast_tracking();
                                                              this.sync_status_toast();
                                                              cx.notify();
                                                          }
                                                      });
                                                  }
                                              },
                                          )
                                      },
                                      on_remove_library: {
                                          let weak = weak.clone();
                                          Rc::new(
                                              move |id: i64,
                                                    _event: &ClickEvent,
                                                    _window: &mut Window,
                                                    app: &mut gpui::App| {
                                                  let _ = weak.update(app, |this, cx| {
                                                      this.dispatch(
                                                          PlaybackCommand::RemoveLibraryItem(id),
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
                                    on_delete_history: {
                                        let weak = weak.clone();
                                        Rc::new(
                                        move |id: i64,
                                              _event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(
                                                    PlaybackCommand::DeleteHistoryItem(id),
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                    },
                                    on_clear_history: {
                                        let weak = weak.clone();
                                        Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.dispatch(PlaybackCommand::ClearHistory, cx);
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
                                    on_settings_command: {
                                        let weak = weak.clone();
                                        Rc::new(
                                            move |command: PlaybackCommand,
                                                  _event: &ClickEvent,
                                                  _window: &mut Window,
                                                  app: &mut gpui::App| {
                                                let _ = weak.update(app, |this, cx| {
                                                    this.dispatch(command, cx);
                                                });
                                            },
                                        )
                                    },
                                    on_go_player: {
                                        let weak = weak.clone();
                                        Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.state.navigate_to(NavigationSection::Player);
                                                cx.notify();
                                            });
                                        },
                                    )
                                    },
                                    on_go_library: {
                                        let weak = weak.clone();
                                        Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.state.navigate_to(NavigationSection::Library);
                                                cx.notify();
                                            });
                                        },
                                    )
                                    },
                                    on_go_history: {
                                        let weak = weak.clone();
                                        Rc::new(
                                        move |_event: &ClickEvent,
                                              _window: &mut Window,
                                              app: &mut gpui::App| {
                                            let _ = weak.update(app, |this, cx| {
                                                this.state.navigate_to(NavigationSection::History);
                                                cx.notify();
                                            });
                                        },
                                    )
                                    },
                                    on_load_demo: transport.on_load_demo.clone(),
                                },
                                &transport,
                            )),
                    ),
            )
            .when(show_bottom_bar, |root| {
                root.child(playback_controls(
                    &snapshot,
                    status_message.as_deref(),
                    &transport,
                ))
            })
            .when_some(toast_layer, |root, layer| root.child(layer))
    }
}
