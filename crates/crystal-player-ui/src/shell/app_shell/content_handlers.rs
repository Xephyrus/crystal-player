//! Builds narrowed per-page handler bags for [`crate::views::render_section`].

use super::*;
use crate::components::player::PlaybackControlHandlers;
use crate::views::{
    ClickHandler, FavoritesHandlers, HistoryHandlers, HomeHandlers, IdClickHandler, LibraryFilter,
    LibraryViewHandlers, PlayerStageHandlers, QueueHandlers, SectionHandlerBundle,
    SettingsHandlers,
};
use gpui::{AnyElement, Bounds, ClickEvent, Pixels, WeakEntity, Window};
use std::rc::Rc;

impl AppShell {
    /// Wires shell actions into the narrowed page-handler bags used by content views.
    pub(super) fn build_section_handlers(
        &self,
        weak: WeakEntity<Self>,
        is_fullscreen: bool,
        url_draft: String,
        search_input: AnyElement,
        transport: &PlaybackControlHandlers,
    ) -> SectionHandlerBundle {
        let on_open_files: ClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    let _ = weak.update(app, |this, cx| {
                        this.begin_open_files(cx);
                    });
                },
            )
        };
        let on_play_library: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    let _ = weak.update(app, |this, cx| {
                        this.dispatch(PlaybackCommand::PlayLibraryItem(id), cx);
                    });
                },
            )
        };
        let on_toggle_favorite: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    let _ = weak.update(app, |this, cx| {
                        this.dispatch(PlaybackCommand::ToggleFavorite(id), cx);
                    });
                },
            )
        };
        let on_add_library_to_queue: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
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
        };
        let on_play_next_library: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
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
        };
        let on_reveal_library: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    let path = weak
                        .update(app, |this, _| this.state.library_source_path(id))
                        .ok()
                        .flatten();
                    let Some(path) = path else {
                        return;
                    };
                    if path.exists() {
                        app.reveal_path(&path);
                    } else {
                        let _ = weak.update(app, |this, cx| {
                            if this.state.discard_missing_library_item(id) {
                                this.reset_status_toast_tracking();
                                this.sync_status_toast(cx);
                                cx.notify();
                            }
                        });
                    }
                },
            )
        };
        let on_remove_library: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    let _ = weak.update(app, |this, cx| {
                        this.dispatch(PlaybackCommand::RemoveLibraryItem(id), cx);
                    });
                },
            )
        };
        let on_play_history: IdClickHandler = {
            let weak = weak.clone();
            Rc::new(
                move |id: i64, _event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    let _ = weak.update(app, |this, cx| {
                        this.dispatch(PlaybackCommand::PlayHistoryItem(id), cx);
                    });
                },
            )
        };

        let queue = QueueHandlers {
            on_queue_select: {
                let weak = weak.clone();
                Rc::new(
                    move |index: usize,
                          _event: &ClickEvent,
                          _window: &mut Window,
                          app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::PlayQueueIndex(index), cx);
                        });
                    },
                )
            },
            on_clear_queue: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::ClearQueue, cx);
                        });
                    },
                )
            },
            on_select_queue_lane: {
                let weak = weak.clone();
                Rc::new(
                    move |lane: QueueLane,
                          _event: &ClickEvent,
                          _window: &mut Window,
                          app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::SelectQueueLane(lane), cx);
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
                            this.dispatch(PlaybackCommand::RemoveQueueIndex(index), cx);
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
                            this.dispatch(PlaybackCommand::MoveQueueIndex { from, to }, cx);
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
                            this.dispatch(PlaybackCommand::PlayQueueIndexNext(index), cx);
                        });
                    },
                )
            },
        };

        let player_stage = PlayerStageHandlers {
            on_video_bounds: {
                let weak = weak.clone();
                Rc::new(
                    move |bounds: Bounds<Pixels>, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.apply_video_bounds(bounds, cx);
                        });
                    },
                )
            },
            video_fallback: self.video_attach_latched_failure,
            video_settling: self.video_geometry_settle > 0,
            is_fullscreen,
            immersive_chrome_active: self.immersive_chrome_active(),
            immersive_chrome_progress: self.immersive_chrome_progress,
            on_toggle_fullscreen: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.navigate_shell(NavigationSection::Player, window, cx);
                            window.toggle_fullscreen();
                            cx.focus_self(window);
                        });
                    },
                )
            },
            on_toggle_play: transport.on_toggle.clone(),
            on_add_subtitle_file: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.begin_add_subtitle_file(cx);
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
        };

        let home = HomeHandlers {
            on_open_files: on_open_files.clone(),
            on_load_demo: transport.on_load_demo.clone(),
            on_go_player: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.navigate_shell(NavigationSection::Player, window, cx);
                        });
                    },
                )
            },
            on_go_library: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.navigate_shell(NavigationSection::Library, window, cx);
                        });
                    },
                )
            },
            on_go_history: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.navigate_shell(NavigationSection::History, window, cx);
                        });
                    },
                )
            },
            on_play_history: on_play_history.clone(),
        };

        let library = LibraryViewHandlers {
            url_draft,
            search_input,
            on_scan_music: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(
                                PlaybackCommand::ScanLibrary(LibraryScanScope::MusicFolder),
                                cx,
                            );
                        });
                    },
                )
            },
            on_scan_demo: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(
                                PlaybackCommand::ScanLibrary(LibraryScanScope::DemoFolder),
                                cx,
                            );
                        });
                    },
                )
            },
            on_choose_folder: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.begin_choose_folder(cx);
                        });
                    },
                )
            },
            on_open_files: on_open_files.clone(),
            on_paste_url: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let text = app
                            .read_from_clipboard()
                            .and_then(|item| item.text())
                            .unwrap_or_default();
                        let _ = weak.update(app, |this, cx| {
                            let trimmed = text.trim();
                            if trimmed.is_empty() {
                                this.state
                                    .set_library_message(crate::i18n::clipboard_no_text());
                            } else {
                                this.url_draft = trimmed.to_owned();
                                this.state.set_library_message(crate::i18n::url_pasted());
                            }
                            cx.notify();
                        });
                    },
                )
            },
            on_play_url: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            let url = this.url_draft.clone();
                            this.dispatch(PlaybackCommand::OpenUrl(url), cx);
                        });
                    },
                )
            },
            on_play_library: on_play_library.clone(),
            on_toggle_favorite: on_toggle_favorite.clone(),
            on_add_library_to_queue: on_add_library_to_queue.clone(),
            on_play_next_library: on_play_next_library.clone(),
            on_reveal_library: on_reveal_library.clone(),
            on_remove_library: on_remove_library.clone(),
            query: self.library_query.clone(),
            search_active: self.library_search_active,
            sort: self.library_sort,
            filter: self.library_filter,
            on_search: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.begin_library_search(window, cx);
                        });
                    },
                )
            },
            on_clear_search: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.clear_library_search(window, cx);
                        });
                    },
                )
            },
            on_search_bounds: {
                let weak = weak.clone();
                Rc::new(
                    move |bounds: Bounds<Pixels>, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, _cx| {
                            this.apply_library_search_bounds(bounds);
                        });
                    },
                )
            },
            on_sort_cycle: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.cycle_library_sort(cx);
                        });
                    },
                )
            },
            on_filter_all: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.set_library_filter(LibraryFilter::All, cx);
                        });
                    },
                )
            },
            on_filter_favorites: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.set_library_filter(LibraryFilter::Favorites, cx);
                        });
                    },
                )
            },
            on_cancel_scan: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::CancelLibraryScan, cx);
                        });
                    },
                )
            },
        };

        let history = HistoryHandlers {
            on_play_history: on_play_history.clone(),
            on_delete_history: {
                let weak = weak.clone();
                Rc::new(
                    move |id: i64,
                          _event: &ClickEvent,
                          _window: &mut Window,
                          app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::DeleteHistoryItem(id), cx);
                        });
                    },
                )
            },
            on_clear_history: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let _ = weak.update(app, |this, cx| {
                            this.dispatch(PlaybackCommand::ClearHistory, cx);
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
        };

        let favorites = FavoritesHandlers {
            on_play_library,
            on_toggle_favorite,
            on_add_library_to_queue,
            on_play_next_library,
            on_reveal_library,
            on_remove_library,
        };

        let settings = SettingsHandlers {
            on_command: {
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
            on_copy_diagnostics: {
                let weak = weak.clone();
                Rc::new(
                    move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                        let text =
                            crystal_player_application::diagnostics::app_diagnostics().as_text();
                        app.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                        let _ = weak.update(app, |this, cx| {
                            this.state
                                .set_status_message(crate::i18n::DIAGNOSTICS_COPIED());
                            cx.notify();
                        });
                    },
                )
            },
            on_open_data_dir: Rc::new(
                move |_event: &ClickEvent, _window: &mut Window, app: &mut gpui::App| {
                    if let Some(dir) = crystal_player_application::diagnostics::app_data_directory()
                    {
                        app.reveal_path(&dir);
                    }
                },
            ),
        };

        SectionHandlerBundle {
            home,
            library,
            history,
            favorites,
            settings,
            queue,
            player_stage,
            on_open_files,
        }
    }
}
