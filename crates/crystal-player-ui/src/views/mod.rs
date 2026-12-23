//! Top-level shell pages.

mod favorites;
mod history;
mod home;
mod library;
mod player;
mod playlist;
mod settings;

use crystal_player_application::{NavigationSection, PlaybackSnapshot};
use gpui::{AnyElement, IntoElement};

use self::{
    favorites::favorites_view, history::history_view, home::home_view, library::library_view,
    player::player_view, playlist::playlist_view, settings::settings_view,
};

/// Renders the main content area for the active navigation section.
pub fn render_section(section: NavigationSection, snapshot: &PlaybackSnapshot) -> AnyElement {
    match section {
        NavigationSection::Home => home_view().into_any_element(),
        NavigationSection::Player => player_view(snapshot).into_any_element(),
        NavigationSection::Library => library_view().into_any_element(),
        NavigationSection::Playlist => playlist_view().into_any_element(),
        NavigationSection::History => history_view().into_any_element(),
        NavigationSection::Favorites => favorites_view().into_any_element(),
        NavigationSection::Settings => settings_view().into_any_element(),
    }
}
