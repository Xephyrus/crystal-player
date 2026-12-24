//! Pure playback/library rule helpers shared by AppState (no engine/IO/UI).

use crystal_player_domain::{LibraryError, MediaItem, MediaSource};
use std::path::Path;
use std::time::Duration;

/// Overlays sticky metadata (title/cover/duration) onto engine-provided media.
pub(super) fn apply_media_overlay(media: &mut MediaItem, overlay: &MediaItem) {
    if !overlay.title.is_empty() {
        media.title = overlay.title.clone();
    }
    if overlay.thumbnail.is_some() {
        media.thumbnail = overlay.thumbnail.clone();
    }
    if media.duration.is_none() {
        media.duration = overlay.duration;
    }
}

/// Decides whether a saved position is meaningful to auto-resume.
///
/// Unknown-duration *local* files may still resume; unknown-duration streams
/// (live/unbounded URLs) never do.
pub(super) fn should_resume(
    position: Duration,
    duration: Option<Duration>,
    is_stream: bool,
) -> bool {
    const MIN_RESUME_POSITION: Duration = Duration::from_secs(5);
    const END_MARGIN: Duration = Duration::from_secs(5);
    if position <= MIN_RESUME_POSITION {
        return false;
    }
    if is_stream && duration.is_none() {
        return false;
    }
    duration.is_none_or(|duration| position.saturating_add(END_MARGIN) < duration)
}

/// Runs prune only when the folder walk finished without gaps.
pub(super) fn resolve_prune_count(
    inventory_complete: bool,
    prune: impl FnOnce() -> Result<usize, LibraryError>,
) -> Result<usize, LibraryError> {
    if inventory_complete { prune() } else { Ok(0) }
}

/// Validates/normalizes an http(s) URL pasted by the user.
pub(super) fn validate_http_url(raw: &str) -> Result<String, LibraryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LibraryError::Unavailable("URL is empty".into()));
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(LibraryError::Unavailable(
            "URL must not contain control characters".into(),
        ));
    }
    if trimmed.chars().any(|ch| ch.is_whitespace() && ch != ' ') {
        return Err(LibraryError::Unavailable(
            "URL must not contain whitespace".into(),
        ));
    }
    let (scheme, raw_rest) = if trimmed
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
    {
        ("https", &trimmed[8..])
    } else if trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
    {
        ("http", &trimmed[7..])
    } else {
        return Err(LibraryError::Unavailable(
            "only http:// and https:// URLs are supported".into(),
        ));
    };
    let authority = raw_rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains(' ') {
        return Err(LibraryError::Unavailable("URL must include a host".into()));
    }
    let rest = raw_rest.replace(' ', "%20");
    Ok(format!("{scheme}://{rest}"))
}

/// Whether a history/session path key is actually a remote URL key.
pub(super) fn looks_like_url_key(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    let lower = raw.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Whether two media sources refer to the same location.
///
/// File paths use separator / case-insensitive keys so Open Files and SQLite
/// history rows for the same clip still match on Windows.
pub(super) fn sources_match(left: &MediaSource, right: &MediaSource) -> bool {
    match (left, right) {
        (MediaSource::File(a), MediaSource::File(b)) => {
            crystal_player_infrastructure::normalize_library_path(a)
                == crystal_player_infrastructure::normalize_library_path(b)
        }
        (MediaSource::Url(a), MediaSource::Url(b)) => a == b,
        _ => false,
    }
}

/// Computes an absolute seek target for a relative seek, clamped only when the
/// media duration is known (streams often report no duration at all).
pub(super) fn relative_seek_target(
    current: Duration,
    duration: Option<Duration>,
    delta_secs: i64,
) -> Duration {
    let offset = Duration::from_secs(delta_secs.unsigned_abs());
    let target = if delta_secs >= 0 {
        current.saturating_add(offset)
    } else {
        current.saturating_sub(offset)
    };
    duration.map_or(target, |duration| target.min(duration))
}
