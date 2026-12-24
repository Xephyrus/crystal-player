//! Selectable media tracks exposed by a playback engine.

/// Kind of a selectable media track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaTrackKind {
    /// Spoken / music audio track.
    Audio,
    /// Subtitle track, including external subtitle files.
    Subtitle,
}

/// One selectable audio or subtitle track reported by the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrack {
    /// Engine-assigned track id (mpv `aid` / `sid`).
    pub id: i64,
    /// Audio or subtitle.
    pub kind: MediaTrackKind,
    /// Optional display title.
    pub title: Option<String>,
    /// Optional language tag (ISO code or human label from the container).
    pub language: Option<String>,
    /// Optional codec name for diagnostics / labels.
    pub codec: Option<String>,
    /// Whether the track is currently selected.
    pub selected: bool,
    /// Whether this is an external subtitle file loaded at runtime.
    pub external: bool,
}
