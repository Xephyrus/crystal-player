//! Media item aggregate.

use super::{MediaId, MediaSource};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// A media item known to the application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    /// Stable identifier.
    pub id: MediaId,
    /// Source used to load playback content.
    pub source: MediaSource,
    /// Human-readable title.
    pub title: String,
    /// Optional known duration.
    pub duration: Option<Duration>,
    /// Optional thumbnail path on disk.
    pub thumbnail: Option<PathBuf>,
}

impl MediaItem {
    /// Creates a media item from a local file path.
    pub fn from_file_path(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let title = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Untitled")
            .to_owned();
        let id = MediaId::new(path.to_string_lossy().into_owned());

        Self {
            id,
            source: MediaSource::File(path),
            title,
            duration: None,
            thumbnail: None,
        }
    }

    /// Creates a media item from a remote URL.
    pub fn from_url(url: impl Into<String>) -> Self {
        let url = url.into();
        let title = display_title_for_url(&url);
        let id = MediaId::new(url.clone());
        Self {
            id,
            source: MediaSource::Url(url),
            title,
            duration: None,
            thumbnail: None,
        }
    }
}

/// Builds a short stream title from an http(s) URL (file · host).
pub fn display_title_for_url(url: &str) -> String {
    let rest = ["https://", "http://"]
        .iter()
        .find(|prefix| {
            url.get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        })
        .map_or(url, |prefix| &url[prefix.len()..]);
    let (host_path, _) = rest.split_once(['?', '#']).unwrap_or((rest, ""));
    let parts: Vec<&str> = host_path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some(host) = parts.first().copied() else {
        return url.to_owned();
    };
    if parts.len() >= 2 {
        let file = parts[parts.len() - 1].replace("%20", " ");
        if !file.is_empty() {
            return format!("{file} · {host}");
        }
    }
    host.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_derive_stream_title_from_url() {
        assert_eq!(
            display_title_for_url("https://cdn.example.com/audio/track%20one.mp3?x=1"),
            "track one.mp3 · cdn.example.com"
        );
        assert_eq!(display_title_for_url("http://example.com/"), "example.com");
        assert_eq!(
            display_title_for_url("HTTPS://Example.com/A.mp3"),
            "A.mp3 · Example.com"
        );
    }
}
