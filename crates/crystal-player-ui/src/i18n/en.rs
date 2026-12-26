//! English UI chrome strings.

use crystal_player_application::{NavigationSection, PlaybackSnapshot, PlaybackState};

pub const BRAND_NAME: &str = "Crystal Player";

pub const SECTION_PREFIX: &str = "Current";

pub const NAV_HOME: &str = "Home";
pub const NAV_PLAYER: &str = "Player";
pub const NAV_LIBRARY: &str = "Library";
pub const NAV_PLAYLIST: &str = "Playlist";
pub const NAV_HISTORY: &str = "History";
pub const NAV_FAVORITES: &str = "Favorites";
pub const NAV_SETTINGS: &str = "Settings";

pub const STATE_IDLE: &str = "Idle";
pub const STATE_LOADING: &str = "Loading";
pub const STATE_PLAYING: &str = "Playing";
pub const STATE_PAUSED: &str = "Paused";
pub const STATE_BUFFERING: &str = "Buffering";
pub const STATE_SEEKING: &str = "Seeking";
pub const STATE_STOPPED: &str = "Stopped";
pub const STATE_ENDED: &str = "Ended";
pub const STATE_ERROR: &str = "Error";
pub const STATE_OPENING_STREAM: &str = "Opening stream";
pub const STATE_LOADING_ELLIPSIS: &str = "Loading…";

pub const TIP_PLAY_PAUSE: &str = "Play / Pause (Space)";
pub const TIP_STOP: &str = "Stop (S)";
pub const TIP_PREV: &str = "Previous (P)";
pub const TIP_NEXT: &str = "Next (N)";
pub const TIP_SEEK_BACK: &str = "Seek back 10s (←)";
pub const TIP_SEEK_FORWARD: &str = "Seek forward 10s (→)";
pub const TIP_MUTE: &str = "Mute / Unmute (M)";
pub const TIP_VOLUME_DOWN: &str = "Volume down (↓)";
pub const TIP_VOLUME_UP: &str = "Volume up (↑)";
pub const TIP_CYCLE_SPEED: &str = "Cycle speed ([ / ])";
pub const TIP_LOAD_DEMO: &str = "Load built-in demo track";
pub const TIP_CANCEL_LOAD: &str = "Cancel in-flight media load";
pub const TIP_FULLSCREEN: &str = "Fullscreen (F)";
pub const TIP_EXIT_FULLSCREEN: &str = "Exit fullscreen (Esc / F)";
pub const TIP_CLEAR_QUEUE: &str = "Clear queue";
pub const TIP_OPEN_FILES: &str = "Open files";
pub const TIP_FAVORITE: &str = "Add to favorites";
pub const TIP_UNFAVORITE: &str = "Remove from favorites";
pub const TIP_WINDOW_MINIMIZE: &str = "Minimize";
pub const TIP_WINDOW_MAXIMIZE: &str = "Maximize";
pub const TIP_WINDOW_RESTORE: &str = "Restore";
pub const TIP_WINDOW_CLOSE: &str = "Close";
pub const TIP_APPEARANCE_LIGHT: &str = "Light theme";
pub const TIP_APPEARANCE_DARK: &str = "Dark theme";
pub const TIP_APPEARANCE_SYSTEM: &str = "System theme";
pub const TIP_APPEARANCE_DEFAULT: &str = "Default dark (built-in)";

pub const BTN_LOAD_DEMO: &str = "Load demo";
pub const BTN_CANCEL_LOAD: &str = "Cancel load";
pub const BTN_FULLSCREEN: &str = "Fullscreen";
pub const BTN_CLEAR_QUEUE: &str = "Clear queue";
pub const BTN_OPEN_FILES: &str = "Open files";
pub const BTN_SCAN_MUSIC: &str = "Scan Music folder";
pub const BTN_SCAN_DEMO: &str = "Scan demo";
pub const BTN_CANCEL_SCAN: &str = "Cancel scan";
pub const BTN_CHOOSE_FOLDER: &str = "Choose folder";
pub const BTN_PASTE_URL: &str = "Paste URL";
pub const BTN_PLAY_STREAM: &str = "Play stream";

pub const PROMPT_OPEN_FILES: &str = "Open media files";
pub const PROMPT_CHOOSE_FOLDER: &str = "Choose a folder to scan";

pub const PAGE_PLAYER: &str = "Player";
pub const PAGE_LIBRARY: &str = "Library";
pub const PAGE_PLAYLIST: &str = "Playlist";
pub const PAGE_HISTORY: &str = "History";
pub const PAGE_FAVORITES: &str = "Favorites";
pub const PAGE_HOME: &str = "Home";
pub const PAGE_SETTINGS: &str = "Settings";

pub const BADGE_AUDIO: &str = "Audio";
pub const BADGE_VIDEO: &str = "Video";
pub const BADGE_STREAM: &str = "Stream";
pub const LIBRARY_KIND_AUDIO: &str = "Local audio";
pub const LIBRARY_KIND_VIDEO: &str = "Local video";
pub const LOADING_MEDIA: &str = "Loading media";
pub const QUEUE_HEADING: &str = "Queue";
pub const QUEUE_LANE_AUDIO: &str = "Audio queue";
pub const QUEUE_LANE_VIDEO: &str = "Video queue";
pub const NO_MEDIA: &str = "No media";
pub const READY: &str = "Ready";
pub const MUTED_SUFFIX: &str = " · muted";
pub const VOLUME_PREFIX: &str = "Volume";
pub const SPEED_PREFIX: &str = "Speed";

pub const HOME_EMPTY_TITLE: &str = "Home";
pub const HOME_EMPTY_BODY: &str = "Recent playback and shortcuts will appear here.";
pub const HOME_NOW_PLAYING: &str = "Now playing";
pub const HOME_SHORTCUTS: &str = "Shortcuts";
pub const HOME_RECENT: &str = "Recent";
pub const HOME_OPEN_PLAYER: &str = "Open player";
pub const SETTINGS_EMPTY_TITLE: &str = "Settings";
pub const SETTINGS_EMPTY_BODY: &str =
    "Playback and appearance preferences will be configured here.";

pub const LIBRARY_EMPTY_TITLE: &str = "Library is empty";
pub const LIBRARY_EMPTY_BODY: &str =
    "Scan a folder, choose a directory, or open files to import local media.";
pub const LIBRARY_DEFAULT_HINT: &str =
    "Scan folders, open files, or paste an http(s) stream URL to build the library and queue.";
pub const LIBRARY_URL_EMPTY: &str = "No URL yet — paste a link, then play the stream";
pub const LIBRARY_SEARCH_PLACEHOLDER: &str = "Search title / artist / album";
pub const LIBRARY_FILTER_ALL: &str = "All";
pub const LIBRARY_FILTER_FAVORITES: &str = "Favorites";
pub const LIBRARY_SORT_DEFAULT: &str = "Default order";
pub const LIBRARY_SORT_TITLE_ASC: &str = "Title A→Z";
pub const LIBRARY_SORT_TITLE_DESC: &str = "Title Z→A";
pub const LIBRARY_SORT_DURATION_ASC: &str = "Duration short→long";
pub const LIBRARY_SORT_DURATION_DESC: &str = "Duration long→short";
pub const LIBRARY_NO_MATCH_TITLE: &str = "No matching items";
pub const LIBRARY_NO_MATCH_BODY: &str = "Adjust the search text or switch the filter.";
pub const TIP_LIBRARY_SEARCH: &str = "Click, then type to search";
pub const TIP_LIBRARY_CLEAR_SEARCH: &str = "Clear search";
pub const TIP_LIBRARY_SORT: &str = "Cycle sort order";
pub const PROMPT_ADD_SUBTITLE: &str = "Choose subtitle file";
pub const TRACK_AUDIO: &str = "Audio";
pub const TRACK_SUBTITLE: &str = "Subtitles";
pub const SUBTITLE_OFF: &str = "Subtitles: off";
/// Suffix appended to external (file) track labels.
pub const TRACK_EXTERNAL_SUFFIX: &str = " · ext";
pub const BTN_ADD_SUBTITLE: &str = "Load subtitles";
pub const TIP_CYCLE_AUDIO_TRACK: &str = "Switch audio track";
pub const TIP_CYCLE_SUBTITLE_TRACK: &str = "Switch subtitle track";
pub const SETTINGS_DIAGNOSTICS: &str = "Data & diagnostics";
pub const SETTINGS_DIAGNOSTICS_HINT: &str = "App version, data folders and support info";
pub const SETTINGS_VERSION: &str = "Version";
pub const SETTINGS_DATA_DIR: &str = "Data folder";
pub const SETTINGS_DATABASE: &str = "Library database";
pub const BTN_COPY_DIAGNOSTICS: &str = "Copy diagnostics";
pub const BTN_OPEN_DATA_DIR: &str = "Open data folder";
pub const DIAGNOSTICS_COPIED: &str = "Diagnostics copied to clipboard.";
pub const TOAST_MORE: &str = "Older notices hidden";
pub const TOAST_CLEAR_ALL: &str = "Dismiss all";
pub const TIP_REVEAL_IN_EXPLORER: &str = "Show in File Explorer";
pub const TIP_CAPTURE_COVER: &str = "Set current frame as cover";
pub const TIP_REMOVE_FROM_LIBRARY: &str = "Remove from library (keeps file)";

pub const PLAYLIST_HINT: &str = "The session queue is restored on launch (without autoplay). Use Open files in the library to add tracks.";
pub const PLAYLIST_HEADING: &str = "Playlist · Queue";
pub const FAVORITES_EMPTY_TITLE: &str = "No favorites yet";
pub const FAVORITES_EMPTY_BODY: &str = "Star items in the library to favorite them.";
pub const FAVORITES_HINT: &str = "Click a row to play; the star toggles favorite.";
pub const HISTORY_EMPTY_TITLE: &str = "No playback history";
pub const HISTORY_EMPTY_BODY: &str = "Played items appear here and can be resumed.";
pub const HISTORY_HINT: &str =
    "Includes local progress and streams; click a row to resume, or delete on the right.";
pub const HISTORY_RESUME: &str = "Click to resume";
pub const HISTORY_RESUME_STREAM: &str = "Stream · click to resume";
pub const TIP_DELETE_HISTORY: &str = "Delete this entry";
pub const TIP_QUEUE_MOVE_UP: &str = "Move up";
pub const TIP_QUEUE_MOVE_DOWN: &str = "Move down";
pub const TIP_QUEUE_REMOVE: &str = "Remove from queue";
pub const TIP_ADD_TO_QUEUE: &str = "Add to queue";
pub const TIP_PLAY_NEXT: &str = "Play next";
pub const BTN_CLEAR_HISTORY: &str = "Clear history";
pub const QUEUE_EMPTY: &str = "Queue is empty. Use Load demo to add a track.";

pub const PLAYER_HINT_SHORT: &str = "Space play · ←→ seek · N/P skip · F fullscreen";

pub const SETTINGS_LANGUAGE: &str = "Language";
pub const SETTINGS_APPEARANCE: &str = "Appearance";
pub const SETTINGS_APPEARANCE_HINT: &str = "Tap an icon: Light / Dark / System / Default dark.";
pub const SETTINGS_PLAYBACK_MODE: &str = "Playback mode";
pub const SETTINGS_PLAYBACK_MODE_HINT: &str = "Shared advance policy for audio and video; queues stay separate, shuffle never mixes kinds, and loop wraps to the first item.";
pub const SETTINGS_LOCALE_ZH: &str = "简体中文";
pub const SETTINGS_LOCALE_EN: &str = "English";
pub const SETTINGS_APPEARANCE_DARK: &str = "Dark";
pub const SETTINGS_APPEARANCE_LIGHT: &str = "Light";
pub const SETTINGS_APPEARANCE_SYSTEM: &str = "System";
pub const SETTINGS_APPEARANCE_DEFAULT: &str = "Default dark";
pub const SETTINGS_MODE_AUTO: &str = "Auto advance";
pub const SETTINGS_MODE_MANUAL: &str = "Don't auto-advance";
pub const SETTINGS_MODE_SHUFFLE: &str = "Shuffle";
pub const SETTINGS_MODE_LOOP: &str = "Loop";

pub fn nav_label(section: NavigationSection) -> &'static str {
    match section {
        NavigationSection::Home => NAV_HOME,
        NavigationSection::Player => NAV_PLAYER,
        NavigationSection::Library => NAV_LIBRARY,
        NavigationSection::Playlist => NAV_PLAYLIST,
        NavigationSection::History => NAV_HISTORY,
        NavigationSection::Favorites => NAV_FAVORITES,
        NavigationSection::Settings => NAV_SETTINGS,
    }
}

pub fn playback_state_label(state: PlaybackState) -> &'static str {
    match state {
        PlaybackState::Idle => STATE_IDLE,
        PlaybackState::Loading => STATE_LOADING,
        PlaybackState::Playing => STATE_PLAYING,
        PlaybackState::Paused => STATE_PAUSED,
        PlaybackState::Buffering => STATE_BUFFERING,
        PlaybackState::Seeking => STATE_SEEKING,
        PlaybackState::Stopped => STATE_STOPPED,
        PlaybackState::Ended => STATE_ENDED,
        PlaybackState::Error => STATE_ERROR,
    }
}

pub fn snapshot_state_label(snapshot: &PlaybackSnapshot) -> &'static str {
    if snapshot.is_load_pending {
        return STATE_LOADING_ELLIPSIS;
    }
    if snapshot.is_streaming() && matches!(snapshot.state, PlaybackState::Loading) {
        return STATE_OPENING_STREAM;
    }
    playback_state_label(snapshot.state)
}
