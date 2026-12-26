//! Simplified Chinese strings for shell chrome (default locale for this phase).

use crystal_player_application::{NavigationSection, PlaybackSnapshot, PlaybackState};

/// Product name shown in the sidebar and about chrome.
pub const BRAND_NAME: &str = "水晶播放器";

/// Current section caption prefix.
pub const SECTION_PREFIX: &str = "当前";

pub const NAV_HOME: &str = "首页";
pub const NAV_PLAYER: &str = "播放器";
pub const NAV_LIBRARY: &str = "媒体库";
pub const NAV_PLAYLIST: &str = "播放列表";
pub const NAV_HISTORY: &str = "历史";
pub const NAV_FAVORITES: &str = "收藏";
pub const NAV_SETTINGS: &str = "设置";

pub const STATE_IDLE: &str = "空闲";
pub const STATE_LOADING: &str = "加载中";
pub const STATE_PLAYING: &str = "播放中";
pub const STATE_PAUSED: &str = "已暂停";
pub const STATE_BUFFERING: &str = "缓冲中";
pub const STATE_SEEKING: &str = "跳转中";
pub const STATE_STOPPED: &str = "已停止";
pub const STATE_ENDED: &str = "已结束";
pub const STATE_ERROR: &str = "出错";
pub const STATE_OPENING_STREAM: &str = "正在打开流";
pub const STATE_LOADING_ELLIPSIS: &str = "加载中…";

pub const TIP_PLAY_PAUSE: &str = "播放 / 暂停 (空格)";
pub const TIP_STOP: &str = "停止 (S)";
pub const TIP_PREV: &str = "上一曲 (P)";
pub const TIP_NEXT: &str = "下一曲 (N)";
pub const TIP_SEEK_BACK: &str = "后退 10 秒 (←)";
pub const TIP_SEEK_FORWARD: &str = "前进 10 秒 (→)";
pub const TIP_MUTE: &str = "静音 / 取消静音 (M)";
pub const TIP_VOLUME_DOWN: &str = "减小音量 (↓)";
pub const TIP_VOLUME_UP: &str = "增大音量 (↑)";
pub const TIP_CYCLE_SPEED: &str = "循环倍速 ([ / ])";
pub const TIP_LOAD_DEMO: &str = "加载内置演示音轨";
pub const TIP_CANCEL_LOAD: &str = "取消正在进行的媒体加载";
pub const TIP_FULLSCREEN: &str = "全屏 (F)";
pub const TIP_EXIT_FULLSCREEN: &str = "退出全屏 (Esc / F)";
pub const TIP_CLEAR_QUEUE: &str = "清空队列";
pub const TIP_OPEN_FILES: &str = "打开文件";
pub const TIP_FAVORITE: &str = "加入收藏";
pub const TIP_UNFAVORITE: &str = "取消收藏";
pub const TIP_WINDOW_MINIMIZE: &str = "最小化";
pub const TIP_WINDOW_MAXIMIZE: &str = "最大化";
pub const TIP_WINDOW_RESTORE: &str = "还原";
pub const TIP_WINDOW_CLOSE: &str = "关闭";
pub const TIP_APPEARANCE_LIGHT: &str = "浅色主题";
pub const TIP_APPEARANCE_DARK: &str = "深色主题";
pub const TIP_APPEARANCE_SYSTEM: &str = "跟随系统";
pub const TIP_APPEARANCE_DEFAULT: &str = "默认深色（应用自带）";

pub const BTN_LOAD_DEMO: &str = "加载演示";
pub const BTN_CANCEL_LOAD: &str = "取消加载";
pub const BTN_FULLSCREEN: &str = "全屏";
pub const BTN_CLEAR_QUEUE: &str = "清空队列";
pub const BTN_OPEN_FILES: &str = "打开文件";
pub const BTN_SCAN_MUSIC: &str = "扫描音乐文件夹";
pub const BTN_SCAN_DEMO: &str = "扫描演示";
pub const BTN_CANCEL_SCAN: &str = "取消扫描";
pub const BTN_CHOOSE_FOLDER: &str = "选择文件夹";
pub const BTN_PASTE_URL: &str = "粘贴链接";
pub const BTN_PLAY_STREAM: &str = "播放流";

pub const PROMPT_OPEN_FILES: &str = "打开媒体文件";
pub const PROMPT_CHOOSE_FOLDER: &str = "选择要扫描的文件夹";

pub const PAGE_PLAYER: &str = "播放器";
pub const PAGE_LIBRARY: &str = "媒体库";
pub const PAGE_PLAYLIST: &str = "播放列表";
pub const PAGE_HISTORY: &str = "历史";
pub const PAGE_FAVORITES: &str = "收藏";
pub const PAGE_HOME: &str = "首页";
pub const PAGE_SETTINGS: &str = "设置";

pub const BADGE_AUDIO: &str = "音频";
pub const BADGE_VIDEO: &str = "视频";
pub const BADGE_STREAM: &str = "流媒体";
pub const LIBRARY_KIND_AUDIO: &str = "本地音频";
pub const LIBRARY_KIND_VIDEO: &str = "本地视频";
pub const LOADING_MEDIA: &str = "正在加载媒体";
pub const QUEUE_HEADING: &str = "队列";
pub const QUEUE_LANE_AUDIO: &str = "音频队列";
pub const QUEUE_LANE_VIDEO: &str = "视频队列";
pub const NO_MEDIA: &str = "暂无媒体";
pub const READY: &str = "就绪";
pub const MUTED_SUFFIX: &str = " · 已静音";
pub const VOLUME_PREFIX: &str = "音量";
pub const SPEED_PREFIX: &str = "倍速";

pub const HOME_EMPTY_TITLE: &str = "首页";
pub const HOME_EMPTY_BODY: &str = "最近播放与快捷入口将显示在这里。";
pub const HOME_NOW_PLAYING: &str = "正在播放";
pub const HOME_SHORTCUTS: &str = "快捷入口";
pub const HOME_RECENT: &str = "最近播放";
pub const HOME_OPEN_PLAYER: &str = "打开播放器";
pub const SETTINGS_EMPTY_TITLE: &str = "设置";
pub const SETTINGS_EMPTY_BODY: &str = "播放与界面偏好将在这里配置。";

pub const SETTINGS_LANGUAGE: &str = "语言";
pub const SETTINGS_APPEARANCE: &str = "外观";
pub const SETTINGS_APPEARANCE_HINT: &str = "点击图标切换：浅色 / 深色 / 系统 / 默认深色。";
pub const SETTINGS_PLAYBACK_MODE: &str = "播放模式";
pub const SETTINGS_PLAYBACK_MODE_HINT: &str =
    "音视频共用此连播策略；队列按媒体类型分开，随机不会跨类型串播，循环播放到队尾后回到第一项。";
pub const SETTINGS_LOCALE_ZH: &str = "简体中文";
pub const SETTINGS_LOCALE_EN: &str = "English";
pub const SETTINGS_APPEARANCE_DARK: &str = "深色";
pub const SETTINGS_APPEARANCE_LIGHT: &str = "浅色";
pub const SETTINGS_APPEARANCE_SYSTEM: &str = "系统";
pub const SETTINGS_APPEARANCE_DEFAULT: &str = "默认深色";
pub const SETTINGS_MODE_AUTO: &str = "自动连播";
pub const SETTINGS_MODE_MANUAL: &str = "不自动连播";
pub const SETTINGS_MODE_SHUFFLE: &str = "随机";
pub const SETTINGS_MODE_LOOP: &str = "循环播放";

pub const LIBRARY_EMPTY_TITLE: &str = "媒体库还是空的";
pub const LIBRARY_EMPTY_BODY: &str = "使用扫描、选择文件夹或打开文件导入本地音视频。";
pub const LIBRARY_DEFAULT_HINT: &str =
    "扫描文件夹、打开文件，或粘贴 http(s) 流地址以构建媒体库与队列。";
pub const LIBRARY_URL_EMPTY: &str = "尚未粘贴链接 — 先点「粘贴链接」，再点「播放流」";
pub const LIBRARY_SEARCH_PLACEHOLDER: &str = "搜索标题 / 艺术家 / 专辑";
pub const LIBRARY_FILTER_ALL: &str = "全部";
pub const LIBRARY_FILTER_FAVORITES: &str = "收藏";
pub const LIBRARY_SORT_DEFAULT: &str = "默认排序";
pub const LIBRARY_SORT_TITLE_ASC: &str = "标题 A→Z";
pub const LIBRARY_SORT_TITLE_DESC: &str = "标题 Z→A";
pub const LIBRARY_SORT_DURATION_ASC: &str = "时长短→长";
pub const LIBRARY_SORT_DURATION_DESC: &str = "时长长→短";
pub const LIBRARY_NO_MATCH_TITLE: &str = "没有匹配的条目";
pub const LIBRARY_NO_MATCH_BODY: &str = "调整搜索关键字或切换筛选条件。";
pub const TIP_LIBRARY_SEARCH: &str = "点击后输入搜索关键字";
pub const TIP_LIBRARY_CLEAR_SEARCH: &str = "清除搜索";
pub const TIP_LIBRARY_SORT: &str = "切换排序方式";
pub const PROMPT_ADD_SUBTITLE: &str = "选择字幕文件";
pub const TRACK_AUDIO: &str = "音轨";
pub const TRACK_SUBTITLE: &str = "字幕";
pub const SUBTITLE_OFF: &str = "字幕：关闭";
/// Suffix appended to external (file) track labels.
pub const TRACK_EXTERNAL_SUFFIX: &str = " · 外挂";
pub const BTN_ADD_SUBTITLE: &str = "加载字幕";
pub const TIP_CYCLE_AUDIO_TRACK: &str = "切换音轨";
pub const TIP_CYCLE_SUBTITLE_TRACK: &str = "切换字幕";
pub const SETTINGS_DIAGNOSTICS: &str = "数据与诊断";
pub const SETTINGS_DIAGNOSTICS_HINT: &str = "应用版本、数据目录与支持信息";
pub const SETTINGS_VERSION: &str = "版本";
pub const SETTINGS_DATA_DIR: &str = "数据目录";
pub const SETTINGS_DATABASE: &str = "媒体库数据库";
pub const BTN_COPY_DIAGNOSTICS: &str = "复制诊断信息";
pub const BTN_OPEN_DATA_DIR: &str = "打开数据目录";
pub const DIAGNOSTICS_COPIED: &str = "诊断信息已复制到剪贴板。";
pub const TOAST_MORE: &str = "还有较早提示已折叠";
pub const TOAST_CLEAR_ALL: &str = "全部关闭";
pub const TIP_REVEAL_IN_EXPLORER: &str = "在文件资源管理器中显示";
pub const TIP_CAPTURE_COVER: &str = "将当前画面设为封面";
pub const TIP_REMOVE_FROM_LIBRARY: &str = "从媒体库移除（不会删除文件）";

pub const PLAYLIST_HINT: &str =
    "启动时会恢复会话队列（不自动播放）。可在媒体库使用「打开文件」添加曲目。";
pub const PLAYLIST_HEADING: &str = "播放列表 · 队列";
pub const FAVORITES_EMPTY_TITLE: &str = "还没有收藏";
pub const FAVORITES_EMPTY_BODY: &str = "在媒体库中点击星标即可收藏。";
pub const FAVORITES_HINT: &str = "点击行即可播放；星标可取消收藏。";
pub const HISTORY_EMPTY_TITLE: &str = "暂无播放历史";
pub const HISTORY_EMPTY_BODY: &str = "播放过的内容会出现在这里，可点击续播。";
pub const HISTORY_HINT: &str = "含本地进度与流媒体记录；点击一行继续播放，右侧可删除单条。";
pub const HISTORY_RESUME: &str = "点击续播";
pub const HISTORY_RESUME_STREAM: &str = "流媒体 · 点击续播";
pub const TIP_DELETE_HISTORY: &str = "删除此记录";
pub const TIP_QUEUE_MOVE_UP: &str = "上移";
pub const TIP_QUEUE_MOVE_DOWN: &str = "下移";
pub const TIP_QUEUE_REMOVE: &str = "从队列移除";
pub const TIP_ADD_TO_QUEUE: &str = "添加到队列";
pub const TIP_PLAY_NEXT: &str = "下一首播放";
pub const BTN_CLEAR_HISTORY: &str = "清空历史";
pub const QUEUE_EMPTY: &str = "队列为空。可用「加载演示」添加曲目。";

pub const PLAYER_HINT_SHORT: &str = "空格播放 · ←→ 跳转 · N/P 切歌 · F 全屏";

/// Maps a navigation section to its short Chinese sidebar label.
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

/// Maps a domain playback state to Chinese chrome text.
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

/// Chinese status line for the control bar / Player meta panel.
pub fn snapshot_state_label(snapshot: &PlaybackSnapshot) -> &'static str {
    if snapshot.is_load_pending {
        return STATE_LOADING_ELLIPSIS;
    }
    if snapshot.is_streaming() && matches!(snapshot.state, PlaybackState::Loading) {
        return STATE_OPENING_STREAM;
    }
    playback_state_label(snapshot.state)
}
