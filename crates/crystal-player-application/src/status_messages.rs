//! Localized status strings for library / history chrome messages.
//!
//! UI chrome copy lives in `crystal-player-ui::i18n`; these helpers cover
//! application-layer `library_message` text that is shown verbatim.

use crate::commands::PlaybackCommandError;
use crate::settings::UiLocale;
use crystal_player_domain::{LibraryError, QueueError, ScanReport};
use crystal_player_engine::EngineError;

/// "Scanning …" while a folder walk is in flight.
pub fn scanning(locale: UiLocale, root: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("正在扫描 {} …", root),
        UiLocale::En => format!("Scanning {} …", root),
    }
}

/// Summary after a folder scan finishes.
pub fn scan_complete(
    locale: UiLocale,
    report: &ScanReport,
    imported: usize,
    pruned: usize,
) -> String {
    let mut details = Vec::new();
    if !report.errors.is_empty() {
        details.push(match locale {
            UiLocale::Zh => format!("{} 个错误", report.errors.len()),
            UiLocale::En => format!("{} error(s)", report.errors.len()),
        });
    }
    if !report.inventory_complete {
        details.push(match locale {
            UiLocale::Zh => "目录未完整遍历，已跳过清理".into(),
            UiLocale::En => "prune skipped (incomplete folder walk)".into(),
        });
    }
    let (separator, prefix) = match locale {
        UiLocale::Zh => ("，", "，"),
        UiLocale::En => (", ", ", "),
    };
    let details = if details.is_empty() {
        String::new()
    } else {
        format!("{prefix}{}", details.join(separator))
    };

    match locale {
        UiLocale::Zh => format!(
            "已扫描 {} 个文件：导入/更新 {imported}，未变 {}，\
             跳过 {}，清理 {pruned}{details}",
            report.scanned_files, report.unchanged_files, report.skipped_files
        ),
        UiLocale::En => format!(
            "Scanned {} file(s): imported/updated {imported}, unchanged {}, \
             skipped {}, pruned {pruned}{details}",
            report.scanned_files, report.unchanged_files, report.skipped_files
        ),
    }
}

/// Scan worker failed.
pub fn scan_failed(locale: UiLocale, error: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("媒体库扫描失败：{error}"),
        UiLocale::En => format!("Library scan failed: {error}"),
    }
}

/// The user requested cancellation; the scan worker is acknowledging it.
pub fn scan_cancelling(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "正在取消扫描…".into(),
        UiLocale::En => "Cancelling scan…".into(),
    }
}

/// A library scan stopped cooperatively before persistence/prune.
pub fn scan_cancelled(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已取消扫描。".into(),
        UiLocale::En => "Scan cancelled.".into(),
    }
}

/// Favorite toggled on.
pub fn favorite_added(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已加入收藏".into(),
        UiLocale::En => "Added to favorites".into(),
    }
}

/// Favorite toggled off.
pub fn favorite_removed(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已取消收藏".into(),
        UiLocale::En => "Removed from favorites".into(),
    }
}

/// One history row deleted.
pub fn history_deleted(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已删除该历史记录".into(),
        UiLocale::En => "History entry deleted".into(),
    }
}

/// All history cleared.
pub fn history_cleared(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已清空播放历史".into(),
        UiLocale::En => "Playback history cleared".into(),
    }
}

/// User canceled an in-flight media load.
pub fn load_canceled(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已取消加载。".into(),
        UiLocale::En => "Load canceled.".into(),
    }
}

/// Stream opened successfully through the lightweight URL path.
pub fn stream_opened(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已打开流媒体；时长已知时可续播。".into(),
        UiLocale::En => "Streaming via mpv — resume applies when duration is known.".into(),
    }
}

/// Stream load failed before the queue was mutated.
pub fn stream_failed(locale: UiLocale, error: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("打开流媒体失败：{error}"),
        UiLocale::En => format!("Failed to open stream: {error}"),
    }
}

/// Open Files finished while skipping some candidates.
pub fn open_paths_skipped(
    locale: UiLocale,
    skipped: usize,
    last_error: Option<&PlaybackCommandError>,
) -> String {
    let detail = last_error
        .map(|error| format!(" ({})", user_error(locale, error)))
        .unwrap_or_default();
    match locale {
        UiLocale::Zh => format!("已打开所选文件；跳过 {skipped} 个无法播放或非媒体文件。{detail}"),
        UiLocale::En => {
            format!("Opened selection; skipped {skipped} unplayable or non-media file(s).{detail}")
        }
    }
}

/// The media library could not be opened at startup.
pub fn library_unavailable(locale: UiLocale, error: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("媒体库不可用：{error}"),
        UiLocale::En => format!("Media library unavailable: {error}"),
    }
}

/// The window-owned video host could not be bound to libmpv.
pub fn video_embed_failed(locale: UiLocale, error: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("视频嵌入失败：{error}"),
        UiLocale::En => format!("Video embed failed: {error}"),
    }
}

/// The native video host itself could not be created.
pub fn video_host_failed(locale: UiLocale, error: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("视频画面宿主创建失败：{error}"),
        UiLocale::En => format!("Video host failed: {error}"),
    }
}

/// Player cannot reach the parent window handle needed for embedding.
pub fn video_embed_unavailable(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "无法嵌入视频画面：未找到窗口句柄。".into(),
        UiLocale::En => "Video embed unavailable: no window handle.".into(),
    }
}

/// A settings change was applied in memory but could not be persisted.
pub fn settings_save_failed(locale: UiLocale, error: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => {
            format!("设置已应用，但保存失败：{error}。重启后设置可能丢失。")
        }
        UiLocale::En => {
            format!(
                "Settings applied, but saving failed: {error}. Changes may be lost after restart."
            )
        }
    }
}

/// A library/history row was appended or promoted in the active queue lane.
pub fn queue_item_added(locale: UiLocale, title: &str, play_next: bool) -> String {
    match (locale, play_next) {
        (UiLocale::Zh, true) => format!("已设为下一首播放：{title}"),
        (UiLocale::Zh, false) => format!("已添加到队列：{title}"),
        (UiLocale::En, true) => format!("Queued to play next: {title}"),
        (UiLocale::En, false) => format!("Added to queue: {title}"),
    }
}

fn known_error_detail(locale: UiLocale, detail: &str) -> Option<String> {
    if let Some(rest) = detail.strip_prefix("scan folder not found: ") {
        return Some(match locale {
            UiLocale::Zh => format!("扫描文件夹不存在：{rest}"),
            UiLocale::En => format!("Scan folder not found: {rest}"),
        });
    }
    if let Some(rest) = detail.strip_prefix("failed to start library scan thread: ") {
        return Some(match locale {
            UiLocale::Zh => format!("无法启动媒体库扫描线程：{rest}"),
            UiLocale::En => format!("Failed to start library scan thread: {rest}"),
        });
    }
    let (zh, en) = match detail {
        "a library scan is already running" => (
            "媒体库正在扫描，请等待完成或先取消。",
            "A library scan is already running.",
        ),
        "refusing to scan a drive root; choose a specific folder instead" => (
            "不能直接扫描磁盘根目录，请选择具体文件夹。",
            "Refusing to scan a drive root; choose a specific folder instead.",
        ),
        "music folder is not available on this system" => (
            "当前系统无法找到音乐文件夹。",
            "The music folder is not available on this system.",
        ),
        "demo media folder was not found" => (
            "未找到演示媒体文件夹。",
            "The demo media folder was not found.",
        ),
        "library scan thread ended unexpectedly" => (
            "媒体库扫描线程意外结束。",
            "The library scan thread ended unexpectedly.",
        ),
        "no existing files were selected" => {
            ("所选文件已不存在。", "No existing files were selected.")
        }
        "no playable files were selected" => (
            "所选文件都不是可播放的媒体。",
            "No playable files were selected.",
        ),
        "media library is not configured" => {
            ("媒体库尚未配置。", "The media library is not configured.")
        }
        "a media load is still in progress" | "a media load is already in progress" => (
            "媒体加载仍在进行，请稍候。",
            "A media load is still in progress.",
        ),
        "URL is empty" => ("URL 为空。", "URL is empty."),
        "URL must not contain control characters" => (
            "URL 不能包含控制字符。",
            "URL must not contain control characters.",
        ),
        "URL must not contain whitespace" => {
            ("URL 不能包含空白字符。", "URL must not contain whitespace.")
        }
        "only http:// and https:// URLs are supported" => (
            "仅支持 http:// 和 https:// 链接。",
            "Only http:// and https:// URLs are supported.",
        ),
        "URL must include a host" => ("URL 必须包含主机名。", "URL must include a host."),
        _ => return None,
    };
    Some(match locale {
        UiLocale::Zh => zh.to_owned(),
        UiLocale::En => en.to_owned(),
    })
}

fn with_error_detail(locale: UiLocale, zh: &str, en: &str, detail: &str) -> String {
    if let Some(known) = known_error_detail(locale, detail) {
        return known;
    }
    match locale {
        UiLocale::Zh => format!("{zh}{detail}"),
        UiLocale::En => format!("{en}{detail}"),
    }
}

/// Localizes a domain library error for user-facing status copy.
pub fn library_error_message(locale: UiLocale, error: &LibraryError) -> String {
    match error {
        LibraryError::Unavailable(detail) => with_error_detail(
            locale,
            "媒体库不可用：",
            "Media library unavailable: ",
            detail,
        ),
        LibraryError::Storage(detail) => with_error_detail(
            locale,
            "媒体库读写失败：",
            "Media library storage error: ",
            detail,
        ),
        LibraryError::NotFound(id) => match locale {
            UiLocale::Zh => format!("未找到媒体库条目（#{id}）。"),
            UiLocale::En => format!("Media library item not found (#{id})."),
        },
        LibraryError::MissingFile(path) => match locale {
            UiLocale::Zh => format!("文件已不存在：{}；已从媒体库移除。", path.display()),
            UiLocale::En => format!(
                "File no longer exists and was removed from the library: {}",
                path.display()
            ),
        },
    }
}

/// Success copy after saving the current video frame as a cover.
pub fn cover_captured(locale: UiLocale) -> String {
    match locale {
        UiLocale::Zh => "已将当前画面保存为封面。".into(),
        UiLocale::En => "Current video frame saved as cover.".into(),
    }
}

/// Confirmation after manually unregistering a library row (file kept on disk).
pub fn library_item_removed(locale: UiLocale, title: &str) -> String {
    match locale {
        UiLocale::Zh => format!("已从媒体库移除「{title}」，原文件仍然保留。"),
        UiLocale::En => {
            format!("Removed \"{title}\" from the library; the original file was kept.")
        }
    }
}

fn queue_error_message(locale: UiLocale, error: &QueueError) -> String {
    match error {
        QueueError::OutOfBounds { index, len } => match locale {
            UiLocale::Zh => format!("队列索引 {index} 超出范围（共 {len} 项）。"),
            UiLocale::En => format!("Queue index {index} is out of bounds (len {len})."),
        },
        QueueError::NoNext => match locale {
            UiLocale::Zh => "没有下一首可播放项。".into(),
            UiLocale::En => "No next item in the queue.".into(),
        },
        QueueError::NoPrevious => match locale {
            UiLocale::Zh => "没有上一首可播放项。".into(),
            UiLocale::En => "No previous item in the queue.".into(),
        },
    }
}

fn engine_error_message(locale: UiLocale, error: &EngineError) -> String {
    match error {
        EngineError::Initialization(detail) => with_error_detail(
            locale,
            "媒体引擎初始化失败：",
            "Media engine initialization failed: ",
            detail,
        ),
        EngineError::LoadFailed(detail) => {
            with_error_detail(locale, "媒体加载失败：", "Failed to load media: ", detail)
        }
        EngineError::PlaybackFailed(detail) => with_error_detail(
            locale,
            "播放操作失败：",
            "Playback operation failed: ",
            detail,
        ),
        EngineError::InvalidState(detail) => with_error_detail(
            locale,
            "当前状态下无法执行该操作：",
            "Invalid engine state: ",
            detail,
        ),
        EngineError::InvalidVolume(detail) => {
            with_error_detail(locale, "音量值无效：", "Invalid volume: ", detail)
        }
        EngineError::InvalidSpeed(detail) => {
            with_error_detail(locale, "播放速度无效：", "Invalid speed: ", detail)
        }
    }
}

/// Formats any [`PlaybackCommandError`] for the current user locale while
/// retaining the underlying diagnostic detail for unusual failures.
pub fn user_error(locale: UiLocale, error: &PlaybackCommandError) -> String {
    match error {
        PlaybackCommandError::NoMedia => match locale {
            UiLocale::Zh => "当前没有已加载的媒体。".into(),
            UiLocale::En => "No media is loaded.".into(),
        },
        PlaybackCommandError::Queue(error) => queue_error_message(locale, error),
        PlaybackCommandError::Engine(error) => engine_error_message(locale, error),
        PlaybackCommandError::Library(error) => library_error_message(locale, error),
        PlaybackCommandError::Settings(message) => message.clone(),
    }
}

/// Wraps a runtime engine diagnostic string shown in the control bar.
pub fn engine_runtime_error(locale: UiLocale, detail: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("播放引擎错误：{detail}"),
        UiLocale::En => format!("Playback engine error: {detail}"),
    }
}

/// Wraps a non-fatal engine startup notice shown in the control bar.
pub fn engine_startup_notice(locale: UiLocale, detail: impl std::fmt::Display) -> String {
    match locale {
        UiLocale::Zh => format!("媒体引擎启动提示：{detail}"),
        UiLocale::En => format!("Media engine startup notice: {detail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_localize_scan_summary_punctuation_and_details() {
        let report = ScanReport {
            scanned_files: 3,
            unchanged_files: 1,
            skipped_files: 1,
            errors: vec!["bad file".into()],
            inventory_complete: false,
            ..Default::default()
        };
        let english = scan_complete(UiLocale::En, &report, 1, 0);
        assert!(english.starts_with("Scanned 3 file(s):"));
        assert!(english.contains(", 1 error(s), prune skipped (incomplete folder walk)"));
        assert!(!english.contains('，'));

        let chinese = scan_complete(UiLocale::Zh, &report, 1, 0);
        assert!(chinese.contains("1 个错误，目录未完整遍历，已跳过清理"));
    }

    #[test]
    fn should_localize_stream_and_open_selection_messages() {
        let english = stream_opened(UiLocale::En);
        assert!(english.contains("resume"));
        assert!(stream_opened(UiLocale::Zh).contains("续播"));
        assert!(stream_failed(UiLocale::En, "timeout").starts_with("Failed to open stream"));
        assert!(stream_failed(UiLocale::Zh, "timeout").starts_with("打开流媒体失败"));
        assert!(video_embed_failed(UiLocale::En, "timeout").starts_with("Video embed failed"));
        assert!(video_embed_unavailable(UiLocale::Zh).contains("未找到窗口句柄"));
        assert!(settings_save_failed(UiLocale::Zh, "denied").starts_with("设置已应用，但保存失败"));
        assert!(settings_save_failed(UiLocale::En, "denied").starts_with("Settings applied"));
        assert_eq!(
            queue_item_added(UiLocale::Zh, "Song", true),
            "已设为下一首播放：Song"
        );
        assert_eq!(
            queue_item_added(UiLocale::En, "Song", false),
            "Added to queue: Song"
        );
    }

    #[test]
    fn should_localize_structured_command_errors() {
        use crystal_player_domain::{LibraryError, QueueError};
        use crystal_player_engine::EngineError;

        assert_eq!(
            user_error(UiLocale::Zh, &PlaybackCommandError::NoMedia),
            "当前没有已加载的媒体。"
        );
        assert_eq!(
            user_error(
                UiLocale::En,
                &PlaybackCommandError::Engine(EngineError::InvalidState(
                    "a media load is still in progress".into()
                ))
            ),
            "A media load is still in progress."
        );
        assert_eq!(
            user_error(
                UiLocale::Zh,
                &PlaybackCommandError::Engine(EngineError::LoadFailed("timeout".into()))
            ),
            "媒体加载失败：timeout"
        );
        assert_eq!(
            user_error(
                UiLocale::En,
                &PlaybackCommandError::Library(LibraryError::Unavailable(
                    "a library scan is already running".into()
                ))
            ),
            "A library scan is already running."
        );
        assert_eq!(
            user_error(
                UiLocale::Zh,
                &PlaybackCommandError::Library(LibraryError::NotFound(7))
            ),
            "未找到媒体库条目（#7）。"
        );
        assert_eq!(
            user_error(
                UiLocale::En,
                &PlaybackCommandError::Queue(QueueError::OutOfBounds { index: 3, len: 2 })
            ),
            "Queue index 3 is out of bounds (len 2)."
        );
        assert!(
            user_error(
                UiLocale::Zh,
                &PlaybackCommandError::Engine(EngineError::LoadFailed(
                    "network unavailable".into()
                ))
            )
            .contains("媒体加载失败：network unavailable")
        );
        assert_eq!(
            user_error(
                UiLocale::Zh,
                &PlaybackCommandError::Settings("已本地化".into())
            ),
            "已本地化"
        );
    }
}
