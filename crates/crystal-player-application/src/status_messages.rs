//! Localized status strings for library / history chrome messages.
//!
//! UI chrome copy lives in `crystal-player-ui::i18n`; these helpers cover
//! application-layer `library_message` text that is shown verbatim.

use crate::commands::PlaybackCommandError;
use crate::settings::UiLocale;
use crystal_player_domain::ScanReport;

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
        .map(|error| format!(" ({error})"))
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
}
