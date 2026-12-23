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

use self::{
    favorites::favorites_view, history::history_view, home::home_view, library::library_view,
    player::player_view, playlist::playlist_view, settings::settings_view,
};

/// Queue / page actions wired by the shell into Player and Playlist views.
pub struct ContentHandlers<Select, Clear, Fullscreen> {
    /// Play the queue item at the given index.
    pub on_queue_select: Select,
    /// Clear the in-memory queue.
    pub on_clear_queue: Clear,
    /// Toggle window fullscreen.
    pub on_toggle_fullscreen: Fullscreen,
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
        NavigationSection::Library => library_view().into_any_element(),
        NavigationSection::Playlist => playlist_view(snapshot, handlers).into_any_element(),
        NavigationSection::History => history_view().into_any_element(),
        NavigationSection::Favorites => favorites_view().into_any_element(),
        NavigationSection::Settings => settings_view().into_any_element(),
    }
}
