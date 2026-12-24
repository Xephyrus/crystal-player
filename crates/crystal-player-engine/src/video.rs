//! Video surface target shared between UI and the media engine.

/// Native window handle for the embedded video VO.
///
/// On Windows, [`Self::window_handle`] is an `HWND` bit-cast to `u64`. The UI
/// owns the child host window; the engine only passes the handle to libmpv via
/// the `wid` property. Geometry and visibility are owned by the UI's host
/// window; duplicating them here would imply the engine applies them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoTarget {
    /// Native window handle (`HWND` on Windows).
    pub window_handle: u64,
}
