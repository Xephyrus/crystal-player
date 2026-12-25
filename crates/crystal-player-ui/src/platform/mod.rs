//! Platform helpers used by the GPUI shell (HWND video host on Windows).

#[cfg(windows)]
mod video_host;

#[cfg(windows)]
pub use video_host::{
    OVERLAY_CUTOUT_LOGICAL, VideoHost, parent_hwnd_from_window, toggle_maximize_window,
};

#[cfg(not(windows))]
mod video_host_stub;

#[cfg(not(windows))]
pub use video_host_stub::{
    OVERLAY_CUTOUT_LOGICAL, VideoHost, parent_hwnd_from_window, toggle_maximize_window,
};
