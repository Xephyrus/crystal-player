//! Domain-port adapters wrapping concrete filesystem / probe implementations.

use crate::metadata::{prepare_video_capture_cover_path, resolve_cover_path};
use crate::scanner::{probe_local_media, scan_media_folder_with_progress};
use crystal_player_domain::{
    LocalMediaMetadata, MediaScanner, ScanProgress, ScanReport, ScannedMedia,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Production [`MediaScanner`] over the recursive folder walker.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsMediaScanner;

impl MediaScanner for FsMediaScanner {
    fn scan_folder_with_progress(
        &self,
        root: &Path,
        fingerprints: &HashMap<String, (u64, i64)>,
        on_progress: &mut dyn FnMut(&ScanProgress),
        should_cancel: &dyn Fn() -> bool,
    ) -> ScanReport {
        scan_media_folder_with_progress(root, fingerprints, on_progress, should_cancel)
    }
}

/// Production [`LocalMediaMetadata`] over lofty / ffmpeg / cover cache helpers.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsLocalMediaMetadata;

impl LocalMediaMetadata for FsLocalMediaMetadata {
    fn probe_local_media(&self, path: &Path) -> Option<ScannedMedia> {
        probe_local_media(path)
    }

    fn resolve_cover_path(&self, media_path: &Path) -> Option<PathBuf> {
        resolve_cover_path(media_path)
    }

    fn prepare_video_capture_cover_path(&self, media_path: &Path) -> Option<PathBuf> {
        prepare_video_capture_cover_path(media_path)
    }
}
