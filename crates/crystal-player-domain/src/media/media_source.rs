//! Media source descriptions.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Describes where media content should be loaded from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaSource {
    /// A local filesystem path.
    File(PathBuf),
    /// A remote or streaming URL.
    Url(String),
}

impl MediaSource {
    /// Creates a file source from a path-like value.
    pub fn from_file(path: impl Into<PathBuf>) -> Self {
        Self::File(path.into())
    }

    /// Creates a URL source.
    pub fn from_url(url: impl Into<String>) -> Self {
        Self::Url(url.into())
    }

    /// Returns a display label suitable for UI placeholders.
    pub fn display_label(&self) -> String {
        match self {
            Self::File(path) => path
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
                .unwrap_or_else(|| path.display().to_string()),
            Self::Url(url) => url.clone(),
        }
    }
}
