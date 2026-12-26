//! Locale-aware UI chrome strings (default: Simplified Chinese).

mod en;
mod zh;

use crystal_player_application::{NavigationSection, PlaybackSnapshot, PlaybackState, UiLocale};
use std::cell::Cell;

thread_local! {
    static LOCALE: Cell<UiLocale> = const { Cell::new(UiLocale::Zh) };
}

/// Installs the active UI locale for subsequent string lookups.
pub fn set_locale(locale: UiLocale) {
    LOCALE.set(locale);
}

/// Returns the locale installed on this UI thread.
pub fn locale() -> UiLocale {
    LOCALE.get()
}

fn pick(zh: &'static str, en: &'static str) -> &'static str {
    match locale() {
        UiLocale::Zh => zh,
        UiLocale::En => en,
    }
}

macro_rules! bilingual {
    ($($name:ident),+ $(,)?) => {
        $(
            #[allow(non_snake_case)]
            pub fn $name() -> &'static str {
                pick(zh::$name, en::$name)
            }
        )+
    };
}

bilingual!(
    BRAND_NAME,
    SECTION_PREFIX,
    NAV_HOME,
    NAV_PLAYER,
    NAV_LIBRARY,
    NAV_PLAYLIST,
    NAV_HISTORY,
    NAV_FAVORITES,
    NAV_SETTINGS,
    STATE_IDLE,
    STATE_LOADING,
    STATE_PLAYING,
    STATE_PAUSED,
    STATE_BUFFERING,
    STATE_SEEKING,
    STATE_STOPPED,
    STATE_ENDED,
    STATE_ERROR,
    STATE_OPENING_STREAM,
    STATE_LOADING_ELLIPSIS,
    TIP_PLAY_PAUSE,
    TIP_STOP,
    TIP_PREV,
    TIP_NEXT,
    TIP_SEEK_BACK,
    TIP_SEEK_FORWARD,
    TIP_MUTE,
    TIP_VOLUME_DOWN,
    TIP_VOLUME_UP,
    TIP_CYCLE_SPEED,
    TIP_LOAD_DEMO,
    TIP_CANCEL_LOAD,
    TIP_FULLSCREEN,
    TIP_EXIT_FULLSCREEN,
    TIP_CLEAR_QUEUE,
    TIP_OPEN_FILES,
    TIP_FAVORITE,
    TIP_UNFAVORITE,
    TIP_WINDOW_MINIMIZE,
    TIP_WINDOW_MAXIMIZE,
    TIP_WINDOW_RESTORE,
    TIP_WINDOW_CLOSE,
    TIP_APPEARANCE_LIGHT,
    TIP_APPEARANCE_DARK,
    TIP_APPEARANCE_SYSTEM,
    TIP_APPEARANCE_DEFAULT,
    BTN_LOAD_DEMO,
    BTN_CANCEL_LOAD,
    BTN_FULLSCREEN,
    BTN_CLEAR_QUEUE,
    BTN_OPEN_FILES,
    BTN_SCAN_MUSIC,
    BTN_SCAN_DEMO,
    BTN_CANCEL_SCAN,
    BTN_CHOOSE_FOLDER,
    BTN_PASTE_URL,
    BTN_PLAY_STREAM,
    PROMPT_OPEN_FILES,
    PROMPT_CHOOSE_FOLDER,
    PAGE_PLAYER,
    PAGE_LIBRARY,
    PAGE_PLAYLIST,
    PAGE_HISTORY,
    PAGE_FAVORITES,
    PAGE_HOME,
    PAGE_SETTINGS,
    BADGE_AUDIO,
    BADGE_VIDEO,
    BADGE_STREAM,
    LIBRARY_KIND_AUDIO,
    LIBRARY_KIND_VIDEO,
    LOADING_MEDIA,
    QUEUE_HEADING,
    QUEUE_LANE_AUDIO,
    QUEUE_LANE_VIDEO,
    NO_MEDIA,
    READY,
    MUTED_SUFFIX,
    VOLUME_PREFIX,
    SPEED_PREFIX,
    HOME_EMPTY_TITLE,
    HOME_EMPTY_BODY,
    HOME_NOW_PLAYING,
    HOME_SHORTCUTS,
    HOME_RECENT,
    HOME_OPEN_PLAYER,
    SETTINGS_EMPTY_TITLE,
    SETTINGS_EMPTY_BODY,
    LIBRARY_EMPTY_TITLE,
    LIBRARY_EMPTY_BODY,
    LIBRARY_DEFAULT_HINT,
    LIBRARY_URL_EMPTY,
    LIBRARY_SEARCH_PLACEHOLDER,
    LIBRARY_FILTER_ALL,
    LIBRARY_FILTER_FAVORITES,
    LIBRARY_SORT_DEFAULT,
    LIBRARY_SORT_TITLE_ASC,
    LIBRARY_SORT_TITLE_DESC,
    LIBRARY_SORT_DURATION_ASC,
    LIBRARY_SORT_DURATION_DESC,
    LIBRARY_NO_MATCH_TITLE,
    LIBRARY_NO_MATCH_BODY,
    TIP_LIBRARY_SEARCH,
    TIP_LIBRARY_CLEAR_SEARCH,
    TIP_LIBRARY_SORT,
    PROMPT_ADD_SUBTITLE,
    TRACK_AUDIO,
    TRACK_SUBTITLE,
    SUBTITLE_OFF,
    TRACK_EXTERNAL_SUFFIX,
    BTN_ADD_SUBTITLE,
    TIP_CYCLE_AUDIO_TRACK,
    TIP_CYCLE_SUBTITLE_TRACK,
    SETTINGS_DIAGNOSTICS,
    SETTINGS_DIAGNOSTICS_HINT,
    SETTINGS_VERSION,
    SETTINGS_DATA_DIR,
    SETTINGS_DATABASE,
    BTN_COPY_DIAGNOSTICS,
    BTN_OPEN_DATA_DIR,
    DIAGNOSTICS_COPIED,
    TOAST_MORE,
    TOAST_CLEAR_ALL,
    TIP_REVEAL_IN_EXPLORER,
    TIP_CAPTURE_COVER,
    TIP_REMOVE_FROM_LIBRARY,
    PLAYLIST_HINT,
    PLAYLIST_HEADING,
    FAVORITES_EMPTY_TITLE,
    FAVORITES_EMPTY_BODY,
    FAVORITES_HINT,
    HISTORY_EMPTY_TITLE,
    HISTORY_EMPTY_BODY,
    HISTORY_HINT,
    HISTORY_RESUME,
    HISTORY_RESUME_STREAM,
    TIP_DELETE_HISTORY,
    TIP_QUEUE_MOVE_UP,
    TIP_QUEUE_MOVE_DOWN,
    TIP_QUEUE_REMOVE,
    TIP_ADD_TO_QUEUE,
    TIP_PLAY_NEXT,
    BTN_CLEAR_HISTORY,
    QUEUE_EMPTY,
    PLAYER_HINT_SHORT,
    SETTINGS_LANGUAGE,
    SETTINGS_APPEARANCE,
    SETTINGS_APPEARANCE_HINT,
    SETTINGS_PLAYBACK_MODE,
    SETTINGS_PLAYBACK_MODE_HINT,
    SETTINGS_LOCALE_ZH,
    SETTINGS_LOCALE_EN,
    SETTINGS_APPEARANCE_DARK,
    SETTINGS_APPEARANCE_LIGHT,
    SETTINGS_APPEARANCE_SYSTEM,
    SETTINGS_APPEARANCE_DEFAULT,
    SETTINGS_MODE_AUTO,
    SETTINGS_MODE_MANUAL,
    SETTINGS_MODE_SHUFFLE,
    SETTINGS_MODE_LOOP,
);

/// Maps a navigation section to its short sidebar label.
pub fn nav_label(section: NavigationSection) -> &'static str {
    match locale() {
        UiLocale::Zh => zh::nav_label(section),
        UiLocale::En => en::nav_label(section),
    }
}

/// Maps a domain playback state to chrome text.
pub fn playback_state_label(state: PlaybackState) -> &'static str {
    match locale() {
        UiLocale::Zh => zh::playback_state_label(state),
        UiLocale::En => en::playback_state_label(state),
    }
}

/// Status line for the control bar / Player meta panel.
pub fn snapshot_state_label(snapshot: &PlaybackSnapshot) -> &'static str {
    match locale() {
        UiLocale::Zh => zh::snapshot_state_label(snapshot),
        UiLocale::En => en::snapshot_state_label(snapshot),
    }
}

/// A folder picker cannot run while another library scan is active.
pub fn scan_already_running() -> &'static str {
    pick(
        "媒体库正在扫描，请等待完成。",
        "A library scan is already running.",
    )
}

/// Clipboard paste produced no usable URL text.
pub fn clipboard_no_text() -> &'static str {
    pick("剪贴板中没有可用文本。", "Clipboard does not contain text.")
}

/// A URL was pasted into the Library draft row.
pub fn url_pasted() -> &'static str {
    pick(
        "已粘贴 URL — 点击「播放流」开始播放。",
        "URL pasted — click Play Stream.",
    )
}

/// The native file picker failed to open.
pub fn file_picker_failed(error: impl std::fmt::Display) -> String {
    match locale() {
        UiLocale::Zh => format!("文件选择失败：{error}"),
        UiLocale::En => format!("File picker failed: {error}"),
    }
}

/// Live count while the scan worker is walking directories.
pub fn scan_progress_enumerating(candidates: usize) -> String {
    match locale() {
        UiLocale::Zh => format!("正在枚举文件… 已发现 {candidates} 个"),
        UiLocale::En => format!("Enumerating files… {candidates} found"),
    }
}

/// Live processed / total count while the scan worker is probing files.
pub fn scan_progress_probing(processed: usize, total: usize) -> String {
    match locale() {
        UiLocale::Zh => format!("正在扫描 {processed}/{total}"),
        UiLocale::En => format!("Scanning {processed}/{total}"),
    }
}

/// Fallback label when a track has no title or language (`#1`, `#2`, …).
pub fn track_untitled(index: usize) -> String {
    format!("#{}", index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_switch_chrome_and_phase_labels_with_locale() {
        set_locale(UiLocale::En);
        assert_eq!(NAV_HOME(), "Home");
        assert_eq!(PAGE_LIBRARY(), "Library");
        assert_eq!(BADGE_STREAM(), "Stream");
        assert_eq!(playback_state_label(PlaybackState::Playing), "Playing");
        assert!(clipboard_no_text().contains("Clipboard"));
        assert_eq!(scan_progress_probing(2, 5), "Scanning 2/5");

        set_locale(UiLocale::Zh);
        assert_eq!(NAV_HOME(), "首页");
        assert_eq!(PAGE_LIBRARY(), "媒体库");
        assert_eq!(BADGE_STREAM(), "流媒体");
        assert_eq!(playback_state_label(PlaybackState::Playing), "播放中");
        assert_eq!(scan_progress_probing(2, 5), "正在扫描 2/5");
        assert_eq!(TRACK_EXTERNAL_SUFFIX(), " · 外挂");
        assert_eq!(track_untitled(0), "#1");

        set_locale(UiLocale::En);
        assert_eq!(TRACK_EXTERNAL_SUFFIX(), " · ext");
    }
}
