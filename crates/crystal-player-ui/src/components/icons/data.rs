//! Lucide path data (viewBox 0 0 24 24, stroke icons). Paths adapted from Lucide (ISC).

/// Named icons used by navigation and the playback bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    Home,
    Clapperboard,
    Library,
    ListMusic,
    History,
    Star,
    StarFilled,
    /// Lucide `star-off` — hover preview when removing a favorite.
    StarOff,
    Settings,
    Play,
    Pause,
    Square,
    SkipBack,
    SkipForward,
    Rewind,
    FastForward,
    Volume2,
    VolumeX,
    FolderOpen,
    Maximize,
    /// Lucide `minimize-2` — exit stage / window fullscreen.
    Minimize2,
    /// Lucide `loader-circle` — spinning media-load indicator.
    LoaderCircle,
    Gauge,
    X,
    Minus,
    Plus,
    Sun,
    Moon,
    Monitor,
    /// Lucide `sparkles` — default / branded appearance preset.
    Sparkles,
    Copy,
    Trash2,
    ArrowUp,
    ArrowDown,
    ListPlus,
    Search,
    /// Lucide `circle-alert` — error toast.
    CircleAlert,
    /// Lucide `info` — informational toast.
    Info,
    /// Lucide `camera` — capture current video frame as cover.
    Camera,
    /// Caption-bar minimize (balanced stroke for title chrome).
    CaptionMinus,
    /// Caption-bar maximize.
    CaptionMaximize,
    /// Caption-bar restore (two overlapping squares).
    CaptionRestore,
    /// Caption-bar close.
    CaptionClose,
}

impl IconName {
    /// Full SVG document bytes for [`gpui::svg::Svg::data`].
    pub fn svg_bytes(self) -> &'static [u8] {
        match self {
            Self::Home => HOME,
            Self::Clapperboard => CLAPPERBOARD,
            Self::Library => LIBRARY,
            Self::ListMusic => LIST_MUSIC,
            Self::History => HISTORY,
            Self::Star => STAR,
            Self::StarFilled => STAR_FILLED,
            Self::StarOff => STAR_OFF,
            Self::Settings => SETTINGS,
            Self::Play => PLAY,
            Self::Pause => PAUSE,
            Self::Square => SQUARE,
            Self::SkipBack => SKIP_BACK,
            Self::SkipForward => SKIP_FORWARD,
            Self::Rewind => REWIND,
            Self::FastForward => FAST_FORWARD,
            Self::Volume2 => VOLUME_2,
            Self::VolumeX => VOLUME_X,
            Self::FolderOpen => FOLDER_OPEN,
            Self::Maximize => MAXIMIZE,
            Self::Minimize2 => MINIMIZE_2,
            Self::LoaderCircle => LOADER_CIRCLE,
            Self::Gauge => GAUGE,
            Self::X => X,
            Self::Minus => MINUS,
            Self::Plus => PLUS,
            Self::Sun => SUN,
            Self::Moon => MOON,
            Self::Monitor => MONITOR,
            Self::Sparkles => SPARKLES,
            Self::Copy => COPY,
            Self::Trash2 => TRASH_2,
            Self::ArrowUp => ARROW_UP,
            Self::ArrowDown => ARROW_DOWN,
            Self::ListPlus => LIST_PLUS,
            Self::Search => SEARCH,
            Self::CircleAlert => CIRCLE_ALERT,
            Self::Info => INFO,
            Self::Camera => CAMERA,
            Self::CaptionMinus => CAPTION_MINUS,
            Self::CaptionMaximize => CAPTION_MAXIMIZE,
            Self::CaptionRestore => CAPTION_RESTORE,
            Self::CaptionClose => CAPTION_CLOSE,
        }
    }
}

macro_rules! lucide {
    ($body:expr) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}

macro_rules! lucide_filled {
    ($body:expr) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}

const HOME: &[u8] = lucide!(
    r#"<path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/>"#
);
const CLAPPERBOARD: &[u8] = lucide!(
    r#"<path d="M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3Z"/><path d="m6.2 5.3 3.1 3.9"/><path d="m12.4 3.4 3.1 4"/><path d="M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>"#
);
const LIBRARY: &[u8] =
    lucide!(r#"<path d="m16 6 4 14"/><path d="M12 6v14"/><path d="M8 8v12"/><path d="M4 4v16"/>"#);
const LIST_MUSIC: &[u8] = lucide!(
    r#"<path d="M21 15V6"/><path d="M18.5 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z"/><path d="M12 12H3"/><path d="M16 6H3"/><path d="M12 18H3"/>"#
);
const HISTORY: &[u8] = lucide!(
    r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#
);
const STAR: &[u8] = lucide!(
    r#"<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#
);
const STAR_FILLED: &[u8] = lucide_filled!(
    r#"<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#
);
const STAR_OFF: &[u8] = lucide!(
    r#"<path d="M8.34 8.34 2 9.27l5 4.87L5.82 21 12 17.77 18.18 21l-.59-3.43"/><path d="M18.65 14.36l.35-2.22 5-4.87-6.91-1L12 2l-1.62 3.29"/><line x1="2" x2="22" y1="2" y2="22"/>"#
);
const SETTINGS: &[u8] = lucide!(
    r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#
);
const PLAY: &[u8] = lucide!(r#"<polygon points="6 3 20 12 6 21 6 3"/>"#);
const PAUSE: &[u8] = lucide!(
    r#"<rect x="14" y="4" width="4" height="16" rx="1"/><rect x="6" y="4" width="4" height="16" rx="1"/>"#
);
const SQUARE: &[u8] = lucide!(r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#);
const SKIP_BACK: &[u8] =
    lucide!(r#"<polygon points="19 20 9 12 19 4 19 20"/><line x1="5" x2="5" y1="19" y2="5"/>"#);
const SKIP_FORWARD: &[u8] =
    lucide!(r#"<polygon points="5 4 15 12 5 20 5 4"/><line x1="19" x2="19" y1="5" y2="19"/>"#);
const REWIND: &[u8] = lucide!(
    r#"<polygon points="11 19 2 12 11 5 11 19"/><polygon points="22 19 13 12 22 5 22 19"/>"#
);
const FAST_FORWARD: &[u8] =
    lucide!(r#"<polygon points="13 19 22 12 13 5 13 19"/><polygon points="2 19 11 12 2 5 2 19"/>"#);
const VOLUME_2: &[u8] = lucide!(
    r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>"#
);
const VOLUME_X: &[u8] = lucide!(
    r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" x2="16" y1="9" y2="15"/><line x1="16" x2="22" y1="9" y2="15"/>"#
);
const FOLDER_OPEN: &[u8] = lucide!(
    r#"<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>"#
);
const MAXIMIZE: &[u8] = lucide!(
    r#"<polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" x2="14" y1="3" y2="10"/><line x1="3" x2="10" y1="21" y2="14"/>"#
);
const MINIMIZE_2: &[u8] = lucide!(
    r#"<polyline points="4 14 10 14 10 20"/><polyline points="20 10 14 10 14 4"/><line x1="14" x2="21" y1="10" y2="3"/><line x1="3" x2="10" y1="21" y2="14"/>"#
);
// Slightly heavier stroke so the retained-scene spinner reads at small sizes.
const LOADER_CIRCLE: &[u8] = concat!(
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">"#,
    r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"/>"#,
    "</svg>"
)
.as_bytes();
const GAUGE: &[u8] = lucide!(r#"<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>"#);
const X: &[u8] = lucide!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);
const CIRCLE_ALERT: &[u8] = lucide!(
    r#"<circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/>"#
);
const INFO: &[u8] =
    lucide!(r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#);
const CAMERA: &[u8] = lucide!(
    r#"<path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3z"/><circle cx="12" cy="13" r="3"/>"#
);
const MINUS: &[u8] = lucide!(r#"<path d="M5 12h14"/>"#);
const PLUS: &[u8] = lucide!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);
const SUN: &[u8] = lucide!(
    r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#
);
const MOON: &[u8] = lucide!(r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#);
const MONITOR: &[u8] = lucide!(
    r#"<rect width="20" height="14" x="2" y="3" rx="2"/><line x1="8" x2="16" y1="21" y2="21"/><line x1="12" x2="12" y1="17" y2="21"/>"#
);
const SPARKLES: &[u8] = lucide!(
    r#"<path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/><path d="M4 17v2"/><path d="M5 18H3"/>"#
);
const COPY: &[u8] = lucide!(
    r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#
);
const TRASH_2: &[u8] = lucide!(
    r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>"#
);
const ARROW_UP: &[u8] = lucide!(r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#);
const ARROW_DOWN: &[u8] = lucide!(r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#);
const LIST_PLUS: &[u8] = lucide!(
    r#"<path d="M11 12H3"/><path d="M16 6H3"/><path d="M16 18H3"/><path d="M18 9v6"/><path d="M21 12h-6"/>"#
);
const SEARCH: &[u8] = lucide!(r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#);
// Caption glyphs share one optical box so min/max/close read at the same weight
// at the 16px caption glyph box used by the title bar.
macro_rules! caption_lucide {
    ($body:expr) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" stroke-linejoin="miter">"#,
            $body,
            "</svg>"
        )
        .as_bytes()
    };
}
const CAPTION_MINUS: &[u8] = caption_lucide!(r#"<path d="M5 12h14"/>"#);
const CAPTION_MAXIMIZE: &[u8] =
    caption_lucide!(r#"<rect x="5.5" y="5.5" width="13" height="13"/>"#);
const CAPTION_RESTORE: &[u8] = caption_lucide!(
    r#"<rect x="8.5" y="4.5" width="11" height="11"/><path d="M4.5 8.5h11v11H4.5z"/>"#
);
const CAPTION_CLOSE: &[u8] =
    caption_lucide!(r#"<path d="M6.5 6.5l11 11"/><path d="M17.5 6.5l-11 11"/>"#);
