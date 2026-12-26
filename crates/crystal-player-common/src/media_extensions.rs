//! Cheap extension tables for openable media vs obvious non-media files.

use std::path::Path;

/// Audio-only containers. Keep these disjoint from [`VIDEO_EXTENSIONS`] so
/// library kind badges do not mis-classify video files (e.g. `.mp4` / `.webm`)
/// as audio when probing fails.
const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "m4a", "m4b", "aac", "ogg", "opus", "wma", "aiff", "aif", "ape", "mka",
];
/// Common video containers accepted by Open Files and folder scans (the engine
/// still validates playability when a file is opened).
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts", "ogv",
];
/// Document/image/archive/code extensions that are clearly not playable media.
/// Used only as a fast skip for explicit Open Files selections; anything else
/// (including uncommon video containers) is handed to the engine for validation.
const NON_MEDIA_EXTENSIONS: &[&str] = &[
    "txt", "md", "json", "toml", "yaml", "yml", "xml", "html", "htm", "css", "js", "mjs", "cjs",
    "jsx", "tsx", "rs", "py", "c", "h", "cc", "cpp", "hpp", "java", "cs", "go", "sh", "bat", "cmd",
    "ps1", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "rtf", "csv", "log", "ini", "cfg",
    "conf", "nfo", "srt", "ass", "ssa", "vtt", "lrc", "jpg", "jpeg", "png", "gif", "webp", "bmp",
    "tif", "tiff", "svg", "ico", "heic", "avif", "zip", "rar", "7z", "tar", "gz", "bz2", "xz",
    "exe", "dll", "sys", "lnk", "torrent",
];

/// True when the path extension is a recognized audio-only container.
pub fn has_audio_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| AUDIO_EXTENSIONS.contains(&extension.as_str()))
}

/// True when the path extension is a recognized video container.
pub fn has_video_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| VIDEO_EXTENSIONS.contains(&extension.as_str()))
}

/// True when the path looks like openable audio or video by extension.
pub fn has_openable_media_extension(path: &Path) -> bool {
    has_audio_extension(path) || has_video_extension(path)
}

/// True when the path is an obvious non-media document/image/archive/code file.
pub fn is_non_media_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .is_some_and(|extension| NON_MEDIA_EXTENSIONS.contains(&extension.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_recognize_openable_audio_and_video_extensions() {
        assert!(has_audio_extension(Path::new("a.wav")));
        assert!(has_audio_extension(Path::new("track.m4a")));
        assert!(has_video_extension(Path::new("clip.MKV")));
        assert!(!has_audio_extension(Path::new("movie.mp4")));
        assert!(has_video_extension(Path::new("movie.mp4")));
        assert!(!has_audio_extension(Path::new("clip.webm")));
        assert!(has_video_extension(Path::new("clip.webm")));
        assert!(has_openable_media_extension(Path::new("movie.mp4")));
        assert!(has_openable_media_extension(Path::new("song.flac")));
        assert!(!has_openable_media_extension(Path::new("notes.txt")));
        assert!(!has_video_extension(Path::new("song.flac")));
        assert!(is_non_media_extension(Path::new("notes.TXT")));
        assert!(!is_non_media_extension(Path::new("movie.3gp")));
        assert!(!is_non_media_extension(Path::new("video.ts")));
    }
}
