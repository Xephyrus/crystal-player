//! Child HWND that libmpv paints into via the `wid` property.

use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::OnceLock;
use tracing::debug;
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOP, MoveWindow, RegisterClassW, SW_HIDE,
    SW_SHOWNA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
    WINDOW_EX_STYLE, WM_DESTROY, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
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
}

/// Owns a Win32 child window used as libmpv's embed target.
#[derive(Debug)]
pub struct VideoHost {
    hwnd: HWND,
    parent: HWND,
    last_rect: Option<HostRect>,
}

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
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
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
        })
    }

    /// Moves/resizes the child into `bounds` when geometry or visibility changes.
    ///
    /// `bounds` are GPUI logical pixels; multiplied by `scale_factor` to get the
    /// parent-client physical pixels expected by `MoveWindow` under Per-Monitor
    /// DPI awareness. Returns `Ok(true)` when a Win32 call was issued,
    /// `Ok(false)` when geometry is unchanged, or `Err` when Win32 rejected it.
    pub fn set_bounds(
        &mut self,
        bounds: Bounds<Pixels>,
        scale_factor: f32,
        visible: bool,
    ) -> Result<bool, String> {
        let scale = scale_factor.max(0.1);
        let next = HostRect {
            x: (f32::from(bounds.origin.x) * scale).round() as i32,
            y: (f32::from(bounds.origin.y) * scale).round() as i32,
            width: (f32::from(bounds.size.width) * scale).round().max(1.0) as i32,
            height: (f32::from(bounds.size.height) * scale).round().max(1.0) as i32,
            visible,
        };
        if self.last_rect == Some(next) {
            return Ok(false);
        }

        // Safety: hwnd is owned by this VideoHost on the UI thread.
        unsafe {
            MoveWindow(self.hwnd, next.x, next.y, next.width, next.height, true)
                .map_err(|error| format!("MoveWindow failed: {error}"))?;
            if next.visible {
                // ShowWindow's return value reports previous visibility, not success.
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
            // Another init path (or hot-reload) may have registered the same name.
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
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
