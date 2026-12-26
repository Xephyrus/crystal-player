//! Top-level shell pages.

mod favorites;
pub(crate) mod handlers;
mod history;
mod home;
mod library;
mod player;
mod playlist;
mod settings;

use crystal_player_application::{NavigationSection, PlaybackSnapshot};
use gpui::{AnyElement, App, Bounds, ClickEvent, IntoElement, Pixels, Window};
use std::rc::Rc;

use self::{
    favorites::favorites_view, history::history_view, home::home_view, library::library_view,
    player::player_view, playlist::playlist_view, settings::settings_view,
};

use crate::components::player::PlaybackControlHandlers;
pub use handlers::{
    FavoritesHandlers, PlayerStageHandlers, QueueHandlers, QueueSelectHandler,
    SectionHandlerBundle, click_handler,
};
pub use history::HistoryHandlers;
pub use home::HomeHandlers;
pub use library::{LibraryFilter, LibrarySort, LibraryViewHandlers};
pub use settings::SettingsHandlers;

/// Simple click callback shared by library/history page actions.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Click callback that carries a stable library/history row id.
pub type IdClickHandler = Rc<dyn Fn(i64, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Click callback that carries the queue lane to select.
pub type LaneClickHandler =
    Rc<dyn Fn(crystal_player_application::QueueLane, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Layout bounds callback for the Player video host region.
pub type BoundsHandler = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static>;

/// Settings page callback that dispatches a [`crystal_player_application::PlaybackCommand`].
pub type SettingsCommandHandler = Rc<
    dyn Fn(crystal_player_application::PlaybackCommand, &ClickEvent, &mut Window, &mut App)
        + 'static,
>;

/// Renders the main content area for the active navigation section.
pub fn render_section(
    section: NavigationSection,
    snapshot: &PlaybackSnapshot,
    handlers: SectionHandlerBundle,
    transport: &PlaybackControlHandlers,
) -> AnyElement {
    match section {
        NavigationSection::Home => home_view(snapshot, handlers.home).into_any_element(),
        NavigationSection::Player => {
            player_view(snapshot, handlers.queue, handlers.player_stage, transport)
                .into_any_element()
        }
        NavigationSection::Library => library_view(snapshot, handlers.library).into_any_element(),
        NavigationSection::Playlist => {
            playlist_view(snapshot, handlers.queue, handlers.on_open_files).into_any_element()
        }
        NavigationSection::History => history_view(snapshot, handlers.history).into_any_element(),
        NavigationSection::Favorites => {
            favorites_view(snapshot, handlers.favorites).into_any_element()
        }
        NavigationSection::Settings => {
            settings_view(&snapshot.settings, handlers.settings).into_any_element()
        }
    }
}
