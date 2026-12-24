//! Top-level shell pages.

mod favorites;
mod history;
mod home;
mod library;
mod player;
mod playlist;
mod settings;

use crystal_player_application::{NavigationSection, PlaybackSnapshot};
use gpui::{AnyElement, App, ClickEvent, IntoElement, Window};
use std::rc::Rc;

use self::{
    favorites::favorites_view, history::history_view, home::home_view, library::library_view,
    player::player_view, playlist::playlist_view, settings::settings_view,
};

/// Simple click callback shared by library/history page actions.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Click callback that carries a stable library/history row id.
pub type IdClickHandler = Rc<dyn Fn(i64, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Queue / page actions wired by the shell into the content views.
pub struct ContentHandlers<Select, Clear, Fullscreen> {
    /// Play the queue item at the given index.
    pub on_queue_select: Select,
    /// Clear the in-memory queue.
    pub on_clear_queue: Clear,
    /// Toggle window fullscreen.
    pub on_toggle_fullscreen: Fullscreen,
    /// Scan the platform Music folder.
    pub on_scan_music: ClickHandler,
    /// Scan the bundled demo folder.
    pub on_scan_demo: ClickHandler,
    /// Open a system folder picker and scan the chosen directory.
    pub on_choose_folder: ClickHandler,
    /// Open a system file picker and enqueue selected audio files.
    pub on_open_files: ClickHandler,
    /// Paste clipboard text into the URL draft field.
    pub on_paste_url: ClickHandler,
    /// Play the current URL draft.
    pub on_play_url: ClickHandler,
    /// Focus the Open URL field.
    pub on_focus_url: ClickHandler,
    /// Current Open URL draft text.
    pub url_draft: String,
    /// Whether the Open URL field is focused.
    pub url_focused: bool,
    /// Focus handle for the Open URL field.
    pub url_focus_handle: gpui::FocusHandle,
    /// Play a library row by id.
    pub on_play_library: IdClickHandler,
    /// Play/resume a history row by id.
    pub on_play_history: IdClickHandler,
    /// Toggle favorite state for a library row by id.
    pub on_toggle_favorite: IdClickHandler,
}

/// Renders the main content area for the active navigation section.
pub fn render_section<Select, Clear, Fullscreen>(
    section: NavigationSection,
    snapshot: &PlaybackSnapshot,
    handlers: ContentHandlers<Select, Clear, Fullscreen>,
) -> AnyElement
where
    Select: Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    Clear: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Fullscreen: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    match section {
        NavigationSection::Home => home_view().into_any_element(),
        NavigationSection::Player => player_view(snapshot, handlers).into_any_element(),
        NavigationSection::Library => library_view(
            snapshot,
            &handlers.url_draft,
            handlers.url_focused,
            &handlers.url_focus_handle,
            handlers.on_scan_music,
            handlers.on_scan_demo,
            handlers.on_choose_folder,
            handlers.on_open_files,
            handlers.on_paste_url,
            handlers.on_play_url,
            handlers.on_focus_url,
            handlers.on_play_library,
            handlers.on_toggle_favorite,
        )
        .into_any_element(),
        NavigationSection::Playlist => playlist_view(snapshot, handlers).into_any_element(),
        NavigationSection::History => {
            history_view(snapshot, handlers.on_play_history).into_any_element()
        }
        NavigationSection::Favorites => favorites_view(
            snapshot,
            handlers.on_play_library,
            handlers.on_toggle_favorite,
        )
        .into_any_element(),
        NavigationSection::Settings => settings_view().into_any_element(),
    }
}
