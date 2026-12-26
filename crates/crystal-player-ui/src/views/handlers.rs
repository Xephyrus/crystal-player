//! Narrowed page-handler bags shared across shell wiring and content views.

use super::history::HistoryHandlers;
use super::home::HomeHandlers;
use super::library::LibraryViewHandlers;
use super::settings::SettingsHandlers;
use super::{
    BoundsHandler, ClickHandler, IdClickHandler, LaneClickHandler, SettingsCommandHandler,
};
use crate::components::player::{QueueIndexHandler, QueueMoveHandler};
use gpui::{App, ClickEvent, Window};
use std::rc::Rc;

/// Queue row select callback (same shape as [`QueueIndexHandler`]).
pub type QueueSelectHandler = QueueIndexHandler;

/// Shared queue actions for Playlist and the Player sidebar queue.
pub struct QueueHandlers {
    pub on_queue_select: QueueSelectHandler,
    pub on_clear_queue: ClickHandler,
    pub on_queue_remove: QueueIndexHandler,
    pub on_queue_move: QueueMoveHandler,
    pub on_queue_play_next: QueueIndexHandler,
    pub on_select_queue_lane: LaneClickHandler,
}

/// Player stage / immersive chrome / video-host callbacks.
pub struct PlayerStageHandlers {
    pub on_video_bounds: BoundsHandler,
    pub video_fallback: bool,
    pub video_settling: bool,
    pub is_fullscreen: bool,
    pub immersive_chrome_progress: f32,
    pub immersive_chrome_active: bool,
    pub on_toggle_fullscreen: ClickHandler,
    pub on_toggle_play: ClickHandler,
    pub on_add_subtitle_file: ClickHandler,
    pub on_settings_command: SettingsCommandHandler,
}

/// Favorites page row actions (same library-id callbacks as Library rows).
pub struct FavoritesHandlers {
    pub on_play_library: IdClickHandler,
    pub on_toggle_favorite: IdClickHandler,
    pub on_add_library_to_queue: IdClickHandler,
    pub on_play_next_library: IdClickHandler,
    pub on_reveal_library: IdClickHandler,
    pub on_remove_library: IdClickHandler,
}

/// Full set of narrowed page handlers built once per frame by the shell.
pub struct SectionHandlerBundle {
    pub home: HomeHandlers,
    pub library: LibraryViewHandlers,
    pub history: HistoryHandlers,
    pub favorites: FavoritesHandlers,
    pub settings: SettingsHandlers,
    pub queue: QueueHandlers,
    pub player_stage: PlayerStageHandlers,
    /// Shared by Playlist (already cloned into Home/Library bags where needed).
    pub on_open_files: ClickHandler,
}

/// Helper to wrap a move-style click closure as [`ClickHandler`].
pub fn click_handler(f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> ClickHandler {
    Rc::new(f)
}
