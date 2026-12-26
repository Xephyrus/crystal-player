//! GPUI render implementation for AppShell, kept separate from action logic.

use super::*;
use crate::i18n;
use crate::shell::shortcuts::{
    CycleSpeedBackward, CycleSpeedForward, ExitFullscreen, GoFavorites, GoHistory, GoHome,
    GoLibrary, GoPlayer, GoPlaylist, GoSettings, PlayNext, PlayPrevious, SeekBackward, SeekForward,
    StopPlayback, ToggleFullscreen, ToggleMute, TogglePlayPause, VolumeDown, VolumeUp,
};
use crate::theme::size_px;
use gpui::{DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, canvas};

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.state.playback_snapshot();
        self.sync_load_pending_since(snapshot.is_load_pending);
        let show_cancel_load = self.show_cancel_load();
        self.sync_status_toast(cx);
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

        if self.restore_shell_focus {
            self.restore_shell_focus = false;
            cx.focus_self(window);
        }

        self.note_window_geometry(window, cx);
        if is_fullscreen {
            self.update_immersive_chrome_hotzone(
                window.mouse_position(),
                true,
                window.bounds(),
                cx,
            );
        }
        self.sync_immersive_chrome_lifecycle(window, cx);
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
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.navigate_shell(section, window, cx);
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
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::TogglePlayPause, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_stop: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::Stop, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_load_demo: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::LoadDemo, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_previous: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::PlayPrevious, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_next: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::PlayNext, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_seek_back: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::SeekBy(-10), cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_seek_forward: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::SeekBy(10), cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_toggle_mute: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::ToggleMute, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_volume_down: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::AdjustVolume(-0.05), cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_volume_up: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::AdjustVolume(0.05), cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_cycle_speed: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::CycleSpeedForward, cx);
                            cx.focus_self(window);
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
                            this.scrub
                                .begin(super::scrub::ScrubTarget::Progress, position);
                            this.seek_from_position(position, false, true, cx);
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
                            this.scrub
                                .begin(super::scrub::ScrubTarget::Volume, position);
                            this.volume_from_position(position, true, cx);
                        });
                    },
                )
            },
            on_progress_bounds: progress_bounds_cb,
            on_volume_bounds: volume_bounds_cb,
            on_cancel_load: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::CancelLoad, cx);
                            cx.focus_self(window);
                        });
                    },
                )
            },
            show_cancel_load,
        };

        // Window-level listeners are independent of the root div's hover state.
        // The immersive strip legitimately occludes the root hitbox to keep
        // clicks from passing through to the stage, so its progress/volume
        // scrubbing must be driven here instead of by root on_mouse_move/up.
        let scrub_pointer_layer = {
            let weak = weak.clone();
            canvas(
                |_bounds, _window, _cx| {},
                move |_bounds, (), window, _cx| {
                    let weak_move = weak.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, app| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let _ = weak_move.update(app, |this, cx| {
                            this.handle_scrub_pointer_move(event, cx);
                            this.update_immersive_chrome_hotzone(
                                event.position,
                                window.is_fullscreen(),
                                window.bounds(),
                                cx,
                            );
                        });
                    });
                    let weak_up = weak.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, app| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        let _ = weak_up.update(app, |this, cx| {
                            this.handle_scrub_pointer_up(event, cx);
                            this.update_immersive_chrome_hotzone(
                                event.position,
                                window.is_fullscreen(),
                                window.bounds(),
                                cx,
                            );
                        });
                    });
                },
            )
            .absolute()
            .size_full()
            .into_any_element()
        };

        div()
            .track_focus(&self.focus_handle)
            .key_context(if search_typing {
                "CrystalPlayerSearch"
            } else {
                "CrystalPlayerShell"
            })
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_library_search_key(event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if !this.library_search_active {
                        return;
                    }
                    // Clicks inside the search field (or its clear control) must
                    // not blur — that was resetting the caret on every re-focus.
                    // Exact contains (no scrub hit-pad) so near-miss clicks blur.
                    if this.library_search_bounds.is_some_and(|bounds| {
                        super::search_input::point_in_bounds(bounds, event.position)
                    }) {
                        return;
                    }
                    this.finish_library_search_input(window, cx);
                }),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                this.open_dropped_files(paths, cx);
            }))
            .size_full()
            .relative()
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
                this.navigate_shell(NavigationSection::Player, window, cx);
                window.toggle_fullscreen();
                cx.focus_self(window);
            }))
            .on_action(cx.listener(|this, _: &ExitFullscreen, window, cx| {
                // Esc is global; only touch CancelLoad while fullscreen so a
                // windowed Esc does not abort loads (or fight Library search).
                if window.is_fullscreen() {
                    if this.state.playback_snapshot().is_load_pending {
                        this.dispatch(PlaybackCommand::CancelLoad, cx);
                    }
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
                this.navigate_shell(NavigationSection::Home, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoPlayer, window, cx| {
                this.navigate_shell(NavigationSection::Player, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoLibrary, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.navigate_shell(NavigationSection::Library, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoPlaylist, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.navigate_shell(NavigationSection::Playlist, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoHistory, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.navigate_shell(NavigationSection::History, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoFavorites, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.navigate_shell(NavigationSection::Favorites, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoSettings, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                this.navigate_shell(NavigationSection::Settings, window, cx);
            }))
            .flex()
            .flex_col()
            .bg(theme.bg_primary())
            .text_color(theme.text_primary())
            .child(scrub_pointer_layer)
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
                                self.build_section_handlers(
                                    weak.clone(),
                                    is_fullscreen,
                                    url_draft,
                                    search_input,
                                    &transport,
                                ),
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
