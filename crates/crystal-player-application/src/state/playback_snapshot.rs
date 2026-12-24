//! Read-only playback snapshot for UI consumption.

use crate::settings::AppSettings;
use crystal_player_domain::{MediaItem, MediaSource, MediaTrack, PlaybackState};
use std::sync::Arc;
use std::time::Duration;

/// Which playlist lane is currently active (audio and video stay separate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueLane {
    /// Local audio / streams without a video track.
    #[default]
    Audio,
    /// Local video (and streams that expose a video track).
    Video,
}

/// One row in the UI-facing playback queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntryView {
    /// Zero-based index in the queue.
    pub index: usize,
    /// Display title.
    pub title: String,
    /// Whether this entry is the current selection.
    pub is_current: bool,
    /// Whether this row is a video container (by extension / URL lane hint).
    pub is_video: bool,
    /// Whether this row is an http(s) stream rather than a local file.
    pub is_stream: bool,
    /// Optional cover / video-frame thumbnail on disk.
    pub thumbnail: Option<std::path::PathBuf>,
}

/// Coarse phase of a background library scan shown in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScanPhaseView {
    /// Walking directories.
    #[default]
    Enumerating,
    /// Probing candidate files.
    Probing,
}

/// Immutable progress snapshot for an in-flight library scan.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanProgressView {
    /// Current scan phase.
    pub phase: ScanPhaseView,
    /// Candidates found (or total once probing).
    pub candidates: usize,
    /// Candidates processed so far.
    pub processed: usize,
    /// Most recently inspected path.
    pub current_path: Option<String>,
}

/// One row in the Library page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntryView {
    /// Stable library row id passed back to the application on click.
    pub id: i64,
    /// Display title.
    pub title: String,
    /// Artist / album subtitle when tagged; empty when untagged (UI fills kind label).
    pub subtitle: String,
    /// Whether this row is a video container (by extension); UI localizes the kind.
    pub is_video: bool,
    /// Optional on-disk cover / video-frame thumbnail.
    pub thumbnail: Option<std::path::PathBuf>,
    /// Preformatted duration clock.
    pub duration_label: String,
    /// Known duration in whole seconds (for UI sorting; `None` = unknown).
    pub duration_secs: Option<u64>,
    /// Whether this row is favorited.
    pub is_favorite: bool,
}

/// One row in the History page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntryView {
    /// Stable history row id passed back to the application on click.
    pub id: i64,
    /// Display title.
    pub title: String,
    /// Preformatted `position / duration` label.
    pub progress_label: String,
    /// Whether this row is an http(s) stream rather than a local file.
    pub is_stream: bool,
    /// Whether the local source is a video container (by extension).
    pub is_video: bool,
    /// Optional cover / video-frame thumbnail when known from the library cache.
    pub thumbnail: Option<std::path::PathBuf>,
}

/// Immutable view of playback state used by the presentation layer.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshot {
    /// Current lifecycle state.
    pub state: PlaybackState,
    /// Currently loaded media, if any.
    pub current_media: Option<MediaItem>,
    /// Playback position.
    pub position: Duration,
    /// Known duration.
    pub duration: Option<Duration>,
    /// Volume in `0.0..=1.0`.
    pub volume: f32,
    /// Playback speed multiplier.
    pub speed: f64,
    /// Whether audio is muted.
    pub is_muted: bool,
    /// Queue rows for the Player / Playlist pages (active lane only).
    pub queue: Vec<QueueEntryView>,
    /// Whether the active queue is the audio or video playlist.
    pub queue_lane: QueueLane,
    /// Number of rows in the audio queue lane, active or stashed.
    pub audio_queue_len: usize,
    /// Number of rows in the video queue lane, active or stashed.
    pub video_queue_len: usize,
    /// Whether previous track is available.
    pub has_previous: bool,
    /// Whether next track is available.
    pub has_next: bool,
    /// Local media-library rows (shared immutable snapshot; cheap to clone).
    pub library: Arc<[LibraryEntryView]>,
    /// Recent playback history rows, most recent first (shared immutable snapshot).
    pub history: Arc<[HistoryEntryView]>,
    /// Whether a background library scan is still running.
    pub is_scanning: bool,
    /// Coarse folder-scan progress while `is_scanning` is true.
    pub scan_progress: Option<ScanProgressView>,
    /// Library scan/status feedback (separate from playback errors).
    pub library_message: Option<String>,
    /// Whether an asynchronous library/history/favorite cache refresh is in flight.
    pub is_refreshing: bool,
    /// Whether a non-blocking media load is pending (CancelLoad is valid).
    pub is_load_pending: bool,
    /// Decoded video frame size when the current media has a video track.
    pub video_size: Option<(u32, u32)>,
    /// Whether a video track is selected (may be true before frame size is known).
    pub has_video_track: bool,
    /// Audio and subtitle tracks reported by the engine (empty when none / mock).
    pub tracks: Vec<MediaTrack>,
    /// User preferences mirrored for the UI shell.
    pub settings: AppSettings,
    /// UI title with extension / parent disambiguation when needed.
    pub display_title: String,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            state: PlaybackState::Idle,
            current_media: None,
            position: Duration::ZERO,
            duration: None,
            volume: crystal_player_common::DEFAULT_VOLUME,
            speed: crystal_player_common::DEFAULT_PLAYBACK_SPEED,
            is_muted: false,
            queue: Vec::new(),
            queue_lane: QueueLane::Audio,
            audio_queue_len: 0,
            video_queue_len: 0,
            has_previous: false,
            has_next: false,
            library: Arc::from([]),
            history: Arc::from([]),
            is_scanning: false,
            scan_progress: None,
            library_message: None,
            is_refreshing: false,
            is_load_pending: false,
            video_size: None,
            has_video_track: false,
            tracks: Vec::new(),
            settings: AppSettings::default(),
            display_title: String::new(),
        }
    }
}

impl PlaybackSnapshot {
    /// Returns whether playback is active.
    pub fn is_playing(&self) -> bool {
        self.state.is_playing()
    }

    /// Returns whether the current media is an http(s) stream.
    pub fn is_streaming(&self) -> bool {
        matches!(
            self.current_media.as_ref().map(|media| &media.source),
            Some(MediaSource::Url(_))
        )
    }

    /// Returns whether the engine reports an active video track.
    ///
    /// Prefers the explicit track flag so HWND attach is not blocked waiting for
    /// `dwidth`/`dheight` under `vo=null`.
    pub fn has_video(&self) -> bool {
        self.has_video_track || self.video_size.is_some_and(|(w, h)| w > 0 && h > 0)
    }

    /// Returns the raw stream URL when the current media is remote.
    pub fn stream_url(&self) -> Option<&str> {
        match self.current_media.as_ref().map(|media| &media.source) {
            Some(MediaSource::Url(url)) => Some(url.as_str()),
            _ => None,
        }
    }

    /// Returns a title suitable for the control bar.
    pub fn title(&self) -> &str {
        if !self.display_title.is_empty() {
            return self.display_title.as_str();
        }
        self.current_media
            .as_ref()
            .map(|media| media.title.as_str())
            .unwrap_or("No media")
    }

    /// Returns a human-readable playback lifecycle label.
    pub fn state_label(&self) -> &'static str {
        if self.is_streaming() && matches!(self.state, PlaybackState::Loading) {
            return "Opening stream";
        }
        self.state.label()
    }

    /// Formats `position / duration` for the control bar.
    pub fn progress_label(&self) -> String {
        let use_hours = needs_hours(self.position, self.duration);
        let position = format_clock_hours(self.position, use_hours);
        match self.duration {
            Some(duration) => {
                format!("{position} / {}", format_clock_hours(duration, use_hours))
            }
            None => format!("{position} / --:--"),
        }
    }

    /// Returns playback progress in `0.0..=1.0` when duration is known.
    pub fn progress_ratio(&self) -> f32 {
        let Some(duration) = self.duration.filter(|d| *d > Duration::ZERO) else {
            return 0.0;
        };
        let ratio = self.position.as_secs_f64() / duration.as_secs_f64();
        ratio.clamp(0.0, 1.0) as f32
    }

    /// Formats the current position clock.
    pub fn position_label(&self) -> String {
        format_clock_hours(self.position, needs_hours(self.position, self.duration))
    }

    /// Formats the duration clock, or a placeholder.
    pub fn duration_label(&self) -> String {
        match self.duration {
            Some(duration) => {
                format_clock_hours(duration, needs_hours(self.position, self.duration))
            }
            None => "--:--".to_owned(),
        }
    }
}

fn needs_hours(position: Duration, duration: Option<Duration>) -> bool {
    position.as_secs() >= 3600 || duration.is_some_and(|d| d.as_secs() >= 3600)
}

/// Formats a duration as `m:ss`, or `h:mm:ss` when ≥ 1 hour.
pub fn format_clock(duration: Duration) -> String {
    format_clock_hours(duration, duration.as_secs() >= 3600)
}

fn format_clock_hours(duration: Duration, use_hours: bool) -> String {
    let total_seconds = duration.as_secs();
    let seconds = total_seconds % 60;
    if use_hours {
        let hours = total_seconds / 3600;
        let minutes = (total_seconds % 3600) / 60;
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        let minutes = total_seconds / 60;
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod video_tests {
    use super::PlaybackSnapshot;

    #[test]
    fn should_detect_video_when_frame_size_is_positive() {
        let mut snapshot = PlaybackSnapshot::default();
        assert!(!snapshot.has_video());
        snapshot.video_size = Some((1920, 1080));
        assert!(snapshot.has_video());
        snapshot.video_size = Some((0, 1080));
        assert!(!snapshot.has_video());
    }

    #[test]
    fn should_detect_video_from_track_flag_without_frame_size() {
        let with_track = PlaybackSnapshot {
            has_video_track: true,
            ..Default::default()
        };
        assert!(with_track.has_video());
        let without = PlaybackSnapshot::default();
        assert!(!without.has_video());
    }
}
