//! Navigation state for the main shell.

use serde::{Deserialize, Serialize};

/// Top-level navigation destinations shown in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavigationSection {
    /// Home / recent content.
    #[default]
    Home,
    /// Dedicated player surface.
    Player,
    /// Local media library.
    Library,
    /// Playlist management.
    Playlist,
    /// Playback history.
    History,
    /// Favorites.
    Favorites,
    /// Application settings.
    Settings,
}

impl NavigationSection {
    /// Returns a stable English label for UI rendering.
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Player => "Player",
            Self::Library => "Library",
            Self::Playlist => "Playlist",
            Self::History => "History",
            Self::Favorites => "Favorites",
            Self::Settings => "Settings",
        }
    }

    /// Returns every navigable section in sidebar order.
    pub fn all() -> [Self; 7] {
        [
            Self::Home,
            Self::Player,
            Self::Library,
            Self::Playlist,
            Self::History,
            Self::Favorites,
            Self::Settings,
        ]
    }
}

/// Tracks the currently selected shell section.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NavigationState {
    current: NavigationSection,
}

impl NavigationState {
    /// Creates navigation state starting at Home.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active section.
    pub fn current(&self) -> NavigationSection {
        self.current
    }

    /// Selects a new section.
    pub fn navigate_to(&mut self, section: NavigationSection) {
        self.current = section;
    }
}
