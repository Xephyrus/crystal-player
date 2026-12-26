//! Platform helpers used by the GPUI shell (HWND video host on Windows).

#[cfg(windows)]
mod video_host;

#[cfg(windows)]
pub use video_host::{
    OVERLAY_CUTOUT_LOGICAL, OverlayCutouts, VideoHost, immersive_chrome_cutout_height,
    immersive_chrome_strip_offset, parent_hwnd_from_window, toggle_maximize_window,
};

#[cfg(not(windows))]
mod video_host_stub;

#[cfg(not(windows))]
pub use video_host_stub::{
    OVERLAY_CUTOUT_LOGICAL, OverlayCutouts, VideoHost, immersive_chrome_cutout_height,
    immersive_chrome_strip_offset, parent_hwnd_from_window, toggle_maximize_window,
};

#[cfg(test)]
mod overlay_mapping_tests {
    use super::{
        OVERLAY_CUTOUT_LOGICAL, immersive_chrome_cutout_height, immersive_chrome_strip_offset,
    };

    #[test]
    fn should_map_cutout_and_strip_offset_from_same_progress() {
        let progress = 0.4;
        let cutout = immersive_chrome_cutout_height(progress);
        let offset = immersive_chrome_strip_offset(progress);
        assert!((cutout - OVERLAY_CUTOUT_LOGICAL * 0.4).abs() < 0.001);
        assert!((offset - OVERLAY_CUTOUT_LOGICAL * 0.6).abs() < 0.001);
        // Revealed band height equals HWND cutout (outer band is always full H).
        assert!((OVERLAY_CUTOUT_LOGICAL - offset - cutout).abs() < 0.001);
        assert!((immersive_chrome_cutout_height(0.0) - 0.0).abs() < 0.001);
        assert!((immersive_chrome_cutout_height(1.0) - OVERLAY_CUTOUT_LOGICAL).abs() < 0.001);
        assert!((immersive_chrome_cutout_height(1.5) - OVERLAY_CUTOUT_LOGICAL).abs() < 0.001);
    }

    #[test]
    fn should_not_derive_cutout_from_content_opacity_curve() {
        // Content fades with ((progress - 0.12) / 0.68); cutout must ignore that.
        let progress = 0.12;
        let opacity = ((progress - 0.12_f32) / 0.68_f32).clamp(0.0, 1.0);
        assert!((opacity - 0.0).abs() < 0.001);
        let cutout = immersive_chrome_cutout_height(progress);
        assert!(
            cutout > 1.0,
            "cutout must already open while content opacity is still 0, got {cutout}"
        );
    }
}
