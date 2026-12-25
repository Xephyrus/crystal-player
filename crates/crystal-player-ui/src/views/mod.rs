//! Top-level shell pages.

mod favorites;
mod history;
mod home;
mod library;
mod player;
mod playlist;
mod settings;

use crystal_player_application::{NavigationSection, PlaybackCommand, PlaybackSnapshot, QueueLane};
use gpui::{AnyElement, App, Bounds, ClickEvent, IntoElement, Pixels, Window};
use std::rc::Rc;

use self::{
    favorites::favorites_view,
    history::history_view,
    home::home_view,
    library::{LibraryViewHandlers, library_view},
    player::player_view,
    playlist::playlist_view,
    settings::{SettingsHandlers, settings_view},
};

use crate::components::player::{PlaybackControlHandlers, QueueIndexHandler, QueueMoveHandler};
pub use history::HistoryHandlers;
pub use home::HomeHandlers;
pub use library::{LibraryFilter, LibrarySort};

/// Simple click callback shared by library/history page actions.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Click callback that carries a stable library/history row id.
pub type IdClickHandler = Rc<dyn Fn(i64, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Click callback that carries the queue lane to select.
pub type LaneClickHandler = Rc<dyn Fn(QueueLane, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Layout bounds callback for the Player video host region.
pub type BoundsHandler = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static>;

/// Settings page callback that dispatches a [`PlaybackCommand`].
pub type SettingsCommandHandler =
    Rc<dyn Fn(PlaybackCommand, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Queue / page actions wired by the shell into the content views.
pub struct ContentHandlers<Select, Clear, Fullscreen> {
    /// Play the queue item at the given index.
    pub on_queue_select: Select,
    /// Clear the in-memory queue.
    pub on_clear_queue: Clear,
    /// Remove one row from the active queue.
    pub on_queue_remove: QueueIndexHandler,
    /// Move a row inside the active queue.
    pub on_queue_move: QueueMoveHandler,
    /// Promote a queue row to immediately after the current row.
    pub on_queue_play_next: QueueIndexHandler,
    /// Append a library item to its queue lane.
    pub on_add_library_to_queue: IdClickHandler,
    /// Promote a library item to play next in its queue lane.
    pub on_play_next_library: IdClickHandler,
    /// Append a history item to its queue lane.
    pub on_add_history_to_queue: IdClickHandler,
    /// Promote a history item to play next in its queue lane.
    pub on_play_next_history: IdClickHandler,
    /// Current library search query.
    pub library_query: String,
    /// Whether the library search field captures keyboard input.
    pub library_search_active: bool,
    /// Current library sort mode.
    pub library_sort: LibrarySort,
    /// Current library favorite filter.
    pub library_filter: LibraryFilter,
    /// Enter library search mode.
    pub on_library_search: ClickHandler,
    /// Clear the library search query.
    pub on_library_clear_search: ClickHandler,
    /// Cycle the library sort mode.
    pub on_library_sort_cycle: ClickHandler,
    /// Show all library rows.
    pub on_library_filter_all: ClickHandler,
    /// Show favorite library rows only.
    pub on_library_filter_favorites: ClickHandler,
    /// Cooperatively cancel the active library scan.
    pub on_cancel_scan: ClickHandler,
    /// Open the subtitle-file picker for the current media.
    pub on_add_subtitle_file: ClickHandler,
    /// Copy version / data-location diagnostics to the clipboard.
    pub on_copy_diagnostics: ClickHandler,
    /// Reveal the application data directory in the OS file manager.
    pub on_open_data_dir: ClickHandler,
    /// Switch the active audio / video queue lane.
    pub on_select_queue_lane: LaneClickHandler,
    /// Toggle window fullscreen.
    pub on_toggle_fullscreen: Fullscreen,
    /// Whether the OS window is currently fullscreen (immersive chrome).
    pub is_fullscreen: bool,
    /// Report the Player artwork / video host layout bounds.
    pub on_video_bounds: BoundsHandler,
    /// Whether video-host attach failed and the Player should fall back to cover art.
    pub video_fallback: bool,
    /// Whether a fullscreen / maximize geometry transition is settling.
    pub video_settling: bool,
    /// Spring value 0..1 driving the immersive bar slide / opacity.
    pub immersive_chrome_progress: f32,
    /// Immersive bar is on-screen or still spring-settling.
    pub immersive_chrome_active: bool,
    /// Toggle play/pause (stage click).
    pub on_toggle_play: ClickHandler,
    /// Scan the platform Music folder.
    pub on_scan_music: ClickHandler,
    /// Scan the bundled demo folder.
    pub on_scan_demo: ClickHandler,
    /// Open a system folder picker and scan the chosen directory.
    pub on_choose_folder: ClickHandler,
    /// Open a system file picker and enqueue selected audio/video files.
    pub on_open_files: ClickHandler,
    /// Paste clipboard text into the URL draft field.
    pub on_paste_url: ClickHandler,
    /// Play the current URL draft.
    pub on_play_url: ClickHandler,
    /// Current Open URL draft text.
    pub url_draft: String,
    /// IME-aware inline Library search input (GPUI EntityInputHandler canvas).
    pub search_input: AnyElement,
    /// Play a library row by id.
    pub on_play_library: IdClickHandler,
    /// Reveal a library file in the OS file manager.
    pub on_reveal_library: IdClickHandler,
    /// Remove a library entry without deleting the file on disk.
    pub on_remove_library: IdClickHandler,
    /// Play/resume a history row by id.
    pub on_play_history: IdClickHandler,
    /// Delete one history row by id.
    pub on_delete_history: IdClickHandler,
    /// Clear all history rows.
    pub on_clear_history: ClickHandler,
    /// Toggle favorite state for a library row by id.
    pub on_toggle_favorite: IdClickHandler,
    /// Dispatch a settings-related playback command.
    pub on_settings_command: SettingsCommandHandler,
    /// Navigate to the Player page (Home shortcut).
    pub on_go_player: ClickHandler,
    /// Navigate to the Library page (Home shortcut).
    pub on_go_library: ClickHandler,
    /// Navigate to the History page (Home shortcut).
    pub on_go_history: ClickHandler,
    /// Load the demo track (Home shortcut).
    pub on_load_demo: ClickHandler,
}

/// Renders the main content area for the active navigation section.
pub fn render_section<Select, Clear, Fullscreen>(
    section: NavigationSection,
    snapshot: &PlaybackSnapshot,
    handlers: ContentHandlers<Select, Clear, Fullscreen>,
    transport: &PlaybackControlHandlers,
) -> AnyElement
where
    Select: Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    Clear: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Fullscreen: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    match section {
        NavigationSection::Home => home_view(
            snapshot,
            HomeHandlers {
                on_open_files: handlers.on_open_files.clone(),
                on_load_demo: handlers.on_load_demo,
                on_go_player: handlers.on_go_player,
                on_go_library: handlers.on_go_library,
                on_go_history: handlers.on_go_history,
                on_play_history: handlers.on_play_history.clone(),
            },
        )
        .into_any_element(),
        NavigationSection::Player => player_view(snapshot, handlers, transport).into_any_element(),
        NavigationSection::Library => library_view(
            snapshot,
            LibraryViewHandlers {
                url_draft: handlers.url_draft,
                search_input: handlers.search_input,
                on_scan_music: handlers.on_scan_music,
                on_scan_demo: handlers.on_scan_demo,
                on_choose_folder: handlers.on_choose_folder,
                on_open_files: handlers.on_open_files,
                on_paste_url: handlers.on_paste_url,
                on_play_url: handlers.on_play_url,
                on_play_library: handlers.on_play_library,
                on_toggle_favorite: handlers.on_toggle_favorite,
                on_add_library_to_queue: handlers.on_add_library_to_queue,
                on_play_next_library: handlers.on_play_next_library,
                on_reveal_library: handlers.on_reveal_library,
                on_remove_library: handlers.on_remove_library,
                query: handlers.library_query,
                search_active: handlers.library_search_active,
                sort: handlers.library_sort,
                filter: handlers.library_filter,
                on_search: handlers.on_library_search,
                on_clear_search: handlers.on_library_clear_search,
                on_sort_cycle: handlers.on_library_sort_cycle,
                on_filter_all: handlers.on_library_filter_all,
                on_filter_favorites: handlers.on_library_filter_favorites,
                on_cancel_scan: handlers.on_cancel_scan,
            },
        )
        .into_any_element(),
        NavigationSection::Playlist => playlist_view(snapshot, handlers).into_any_element(),
        NavigationSection::History => history_view(
            snapshot,
            HistoryHandlers {
                on_play_history: handlers.on_play_history,
                on_delete_history: handlers.on_delete_history,
                on_clear_history: handlers.on_clear_history,
                on_add_history_to_queue: handlers.on_add_history_to_queue,
                on_play_next_history: handlers.on_play_next_history,
            },
        )
        .into_any_element(),
        NavigationSection::Favorites => favorites_view(
            snapshot,
            handlers.on_play_library,
            handlers.on_toggle_favorite,
            handlers.on_add_library_to_queue,
            handlers.on_play_next_library,
            handlers.on_reveal_library,
            handlers.on_remove_library,
        )
        .into_any_element(),
        NavigationSection::Settings => settings_view(
            &snapshot.settings,
            SettingsHandlers {
                on_command: handlers.on_settings_command,
                on_copy_diagnostics: handlers.on_copy_diagnostics,
                on_open_data_dir: handlers.on_open_data_dir,
            },
        )
        .into_any_element(),
    }
}
