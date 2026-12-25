//! Child HWND that libmpv paints into via the `wid` property.

use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::OnceLock;
use tracing::debug;
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, CombineRgn, CreateRectRgn, DeleteObject, GetStockObject, HBRUSH, HGDIOBJ,
    RGN_DIFF, RGN_ERROR, SetWindowRgn,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumChildWindows, GWL_EXSTYLE, GetParent,
    GetWindowLongPtrW, HTTRANSPARENT, HWND_TOP, IsZoomed, MoveWindow, RegisterClassW, SW_HIDE,
    SW_MAXIMIZE, SW_RESTORE, SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow, ShowWindowAsync,
    WM_DESTROY, WM_NCHITTEST, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};
use windows::core::{PCWSTR, w};

const VIDEO_HOST_CLASS: PCWSTR = w!("CrystalPlayerVideoHost");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HostRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    visible: bool,
    /// Bottom-right corner hole so GPUI overlays (fullscreen) stay visible.
    cutout: i32,
}

/// Owns a Win32 child window used as libmpv's embed target.
#[derive(Debug)]
pub struct VideoHost {
    hwnd: HWND,
    parent: HWND,
    last_rect: Option<HostRect>,
    /// Throttles descendant click-through refreshes while geometry is stable.
    click_through_tick: u8,
}

/// Bottom-right overlay reservation in logical pixels (fullscreen hit + margin).
///
/// The embed HWND still spans the full stage; a window-region hole exposes the
/// GPUI fullscreen control without shrinking the video plate (letterboxing).
pub const OVERLAY_CUTOUT_LOGICAL: f32 = 48.0;

impl VideoHost {
    /// Creates a child of `parent_hwnd` (top-level GPUI window).
    pub fn create(parent_hwnd: u64) -> Result<Self, String> {
        register_class()?;
        let parent = HWND(parent_hwnd as *mut _);
        if parent.0.is_null() {
            return Err("parent HWND is null".into());
        }

        // Safety: parent is a live top-level window owned by the UI thread; class
        // is registered once. The child is destroyed in Drop before the parent.
        // WS_EX_TRANSPARENT (+ NOACTIVATE) makes the embed surface click-through
        // so GPUI can receive stage clicks (play/pause) and overlay controls.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                VIDEO_HOST_CLASS,
                w!(""),
                WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                Some(parent),
                None,
                None,
                None,
            )
        }
        .map_err(|error| format!("CreateWindowExW failed: {error}"))?;

        debug!(?hwnd, "created video host child window");
        Ok(Self {
            hwnd,
            parent,
            last_rect: None,
            click_through_tick: 0,
        })
    }

    /// Clears cached geometry and hides the plate so the next [`Self::set_bounds`]
    /// can land on the final centered rect without a top-left morph.
    pub fn prepare_for_geometry_jump(&mut self) {
        self.last_rect = None;
        // Safety: hwnd is owned by this VideoHost on the UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Moves/resizes the child into `bounds` when geometry or visibility changes.
    ///
    /// `bounds` are GPUI logical pixels; multiplied by `scale_factor` to get the
    /// parent-client physical pixels expected by `MoveWindow` under Per-Monitor
    /// DPI awareness. Returns `Ok(true)` when a Win32 call was issued,
    /// `Ok(false)` when geometry is unchanged, or `Err` when Win32 rejected it.
    ///
    /// `overlay_cutout` punches a bottom-right region hole (logical px) so the
    /// stage fullscreen control stays visible above libmpv pixels. The HWND
    /// itself always covers the full stage so keepaspect video can fill it.
    pub fn set_bounds(
        &mut self,
        bounds: Bounds<Pixels>,
        scale_factor: f32,
        visible: bool,
        overlay_cutout: f32,
    ) -> Result<bool, String> {
        let scale = scale_factor.max(0.1);
        let width = (f32::from(bounds.size.width) * scale).round().max(1.0) as i32;
        let height = (f32::from(bounds.size.height) * scale).round().max(1.0) as i32;
        let cutout = if overlay_cutout > 0.0 && visible {
            ((overlay_cutout * scale).round() as i32).clamp(0, width.min(height).saturating_sub(1))
        } else {
            0
        };
        let next = HostRect {
            x: (f32::from(bounds.origin.x) * scale).round() as i32,
            y: (f32::from(bounds.origin.y) * scale).round() as i32,
            width,
            height,
            visible,
            cutout,
        };
        if self.last_rect == Some(next) {
            // Geometry unchanged, but mpv may spawn GPU children later — refresh
            // click-through periodically without paying EnumChildWindows every frame.
            if next.visible {
                self.click_through_tick = self.click_through_tick.wrapping_add(1);
                if self.click_through_tick % 4 == 0 {
                    apply_click_through_tree(self.hwnd);
                }
            }
            return Ok(false);
        }

        // Safety: hwnd is owned by this VideoHost on the UI thread.
        unsafe {
            MoveWindow(self.hwnd, next.x, next.y, next.width, next.height, true)
                .map_err(|error| format!("MoveWindow failed: {error}"))?;
            apply_overlay_region(self.hwnd, next.width, next.height, next.cutout)?;
            if next.visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNA);
                // Keep the embed surface above GPUI's D3D layer without stealing focus.
                SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
                .map_err(|error| format!("SetWindowPos failed: {error}"))?;
                apply_click_through_tree(self.hwnd);
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        self.last_rect = Some(next);
        Ok(true)
    }

    /// HWND bit-cast for [`crystal_player_application::VideoTarget`].
    pub fn hwnd_u64(&self) -> u64 {
        self.hwnd.0 as u64
    }

    /// Parent HWND used when creating this host.
    pub fn parent_u64(&self) -> u64 {
        self.parent.0 as u64
    }
}

impl Drop for VideoHost {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            // Safety: destroy on the UI thread that created the window.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = HWND::default();
        }
    }
}

/// Reads the Win32 HWND from a GPUI [`Window`].
pub fn parent_hwnd_from_window(window: &Window) -> Option<u64> {
    // Prefer the trait method — GPUI's inherent `window_handle()` returns AnyWindowHandle.
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => {
            let hwnd = win32.hwnd.get() as u64;
            (hwnd != 0).then_some(hwnd)
        }
        _ => None,
    }
}

/// Toggles Windows maximize / restore for the GPUI top-level window.
///
/// GPUI's `Window::zoom_window` maps to `SW_MAXIMIZE` on Windows (it does not
/// restore), so the custom titlebar uses this helper to close the loop.
/// Returns `false` when the HWND is unavailable so callers can fall back.
pub fn toggle_maximize_window(window: &Window) -> bool {
    let Some(hwnd) = parent_hwnd_from_window(window) else {
        return false;
    };
    let hwnd = HWND(hwnd as *mut _);
    // Safety: hwnd is the live top-level window owned by this UI thread.
    let command = unsafe {
        if IsZoomed(hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        }
    };
    unsafe { ShowWindowAsync(hwnd, command).as_bool() }
}

/// Full-stage region with an optional bottom-right hole for GPUI overlays.
///
/// Safety: `hwnd` must be a live window on the UI thread. On success
/// `SetWindowRgn` takes ownership of the created HRGN.
unsafe fn apply_overlay_region(
    hwnd: HWND,
    width: i32,
    height: i32,
    cutout: i32,
) -> Result<(), String> {
    if cutout <= 0 {
        let _ = unsafe { SetWindowRgn(hwnd, None, true) };
        return Ok(());
    }

    let full = unsafe { CreateRectRgn(0, 0, width, height) };
    if full.is_invalid() {
        return Err("CreateRectRgn(full) failed".into());
    }
    let hole = unsafe {
        CreateRectRgn(
            (width - cutout).max(0),
            (height - cutout).max(0),
            width,
            height,
        )
    };
    if hole.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(full.0)) };
        return Err("CreateRectRgn(hole) failed".into());
    }
    let combined = unsafe { CombineRgn(Some(full), Some(full), Some(hole), RGN_DIFF) };
    let _ = unsafe { DeleteObject(HGDIOBJ(hole.0)) };
    if combined == RGN_ERROR {
        let _ = unsafe { DeleteObject(HGDIOBJ(full.0)) };
        return Err("CombineRgn(RGN_DIFF) failed".into());
    }
    // SetWindowRgn takes ownership of `full` on success (nonzero return).
    if unsafe { SetWindowRgn(hwnd, Some(full), true) } == 0 {
        let _ = unsafe { DeleteObject(HGDIOBJ(full.0)) };
        return Err("SetWindowRgn failed".into());
    }
    Ok(())
}

fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            // Black stock brush so the plate does not flash system-window beige.
            let black = unsafe { GetStockObject(BLACK_BRUSH) };
            let class = WNDCLASSW {
                lpfnWndProc: Some(video_host_wnd_proc),
                hbrBackground: HBRUSH(black.0),
                lpszClassName: VIDEO_HOST_CLASS,
                ..Default::default()
            };
            // Safety: registers a process-global window class once.
            let atom = unsafe { RegisterClassW(&class) };
            if atom != 0 {
                return Ok(());
            }
            let err = unsafe { GetLastError() };
            if err == ERROR_CLASS_ALREADY_EXISTS {
                Ok(())
            } else {
                Err(format!(
                    "RegisterClassW for CrystalPlayerVideoHost failed: {err:?}"
                ))
            }
        })
        .clone()
}

unsafe extern "system" fn video_host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DESTROY => LRESULT(0),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Marks `root`, its descendants, and sibling children of `parent` with
/// `WS_EX_TRANSPARENT` so mouse hits fall through to GPUI (stage toggle /
/// fullscreen). libmpv may spawn GPU surfaces as siblings of our host.
fn apply_click_through_tree(root: HWND) {
    // Safety: root is our video-host HWND on the UI thread.
    unsafe {
        apply_click_through(root);
        let _ = EnumChildWindows(Some(root), Some(enum_click_through_proc), LPARAM(0));
        if let Ok(parent) = GetParent(root) {
            if !parent.0.is_null() {
                let _ = EnumChildWindows(
                    Some(parent),
                    Some(enum_sibling_click_through_proc),
                    LPARAM(root.0 as isize),
                );
            }
        }
    }
}

unsafe extern "system" fn enum_sibling_click_through_proc(
    hwnd: HWND,
    lparam: LPARAM,
) -> windows::core::BOOL {
    let skip = HWND(lparam.0 as *mut _);
    if hwnd != skip {
        // Safety: callback runs on the UI thread for children of the GPUI parent.
        unsafe { apply_click_through(hwnd) };
    }
    windows::core::BOOL(1)
}

unsafe extern "system" fn enum_click_through_proc(
    hwnd: HWND,
    _lparam: LPARAM,
) -> windows::core::BOOL {
    // Safety: callback runs on the UI thread for children of our host.
    unsafe { apply_click_through(hwnd) };
    windows::core::BOOL(1)
}

unsafe fn apply_click_through(hwnd: HWND) {
    let prev = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let next = prev | (WS_EX_TRANSPARENT.0 as isize) | (WS_EX_NOACTIVATE.0 as isize);
    if next != prev {
        let _ = unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next) };
        // GWL_EXSTYLE changes are not picked up by hit-testing until the
        // window frame is recalculated; without this the host / mpv child
        // keeps swallowing stage clicks even though WS_EX_TRANSPARENT is set.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
        };
    }
}
