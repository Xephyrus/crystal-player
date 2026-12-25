//! Windows Shell thumbnail fallback for local video files.
//!
//! `resolve_cover_path` prefers sidecars, embedded art, then ffmpeg frames.
//! When ffmpeg is not installed, Explorer's thumbnail providers can still
//! produce a frame for common containers. We ask `IShellItemImageFactory` for
//! a 320x180 thumbnail and write a plain 24-bit BMP (GPUI decodes BMP too), so
//! no extra image codec dependency is needed.

use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{PROPERTYKEY, RPC_E_CHANGED_MODE, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_BIGGERSIZEOK,
    SIIGBF_THUMBNAILONLY,
};
use windows::core::{GUID, PCWSTR};

const THUMBNAIL_WIDTH: i32 = 320;
const THUMBNAIL_HEIGHT: i32 = 180;
const MAX_BITMAP_DIMENSION: i32 = 4096;
const BMP_FILE_HEADER: u32 = 14;
const BMP_INFO_HEADER: u32 = 40;
/// `PKEY_Media_Duration` (100ns ticks) from the Windows property system.
const PKEY_MEDIA_DURATION: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x64440490_4c8b_11d1_8b70_080036b11a03),
    pid: 3,
};

struct ComInitialization {
    needs_uninitialize: bool,
}

impl Drop for ComInitialization {
    fn drop(&mut self) {
        if self.needs_uninitialize {
            // SAFETY: paired with a successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Initializes STA COM for this worker thread.
///
/// Returns `None` for unexpected COM failures. `RPC_E_CHANGED_MODE` means the
/// thread is already initialized in another mode; Shell interfaces can still be
/// used, but we must not call `CoUninitialize` in that case.
fn initialize_com() -> Option<ComInitialization> {
    // SAFETY: null reserved parameter is allowed; matching uninitialize is in Drop.
    let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if result.is_ok() {
        Some(ComInitialization {
            needs_uninitialize: true,
        })
    } else if result == RPC_E_CHANGED_MODE {
        Some(ComInitialization {
            needs_uninitialize: false,
        })
    } else {
        None
    }
}

/// Asks the Windows Shell for a video thumbnail and stores it as BMP.
///
/// Returns `false` when no thumbnail provider is installed for the file or
/// when the Shell/GDI conversion fails. Callers treat this as an optional
/// enrichment and keep their icon placeholder.
pub fn save_thumbnail(media_path: &Path, destination: &Path) -> bool {
    if !media_path.is_file() {
        return false;
    }
    let Some(com) = initialize_com() else {
        return false;
    };
    let result = try_save_thumbnail(media_path, destination);
    drop(com);
    result
}

/// Reads `System.Media.Duration` via the Shell property system.
///
/// This works for common video containers (including AVI) without requiring
/// ffmpeg to be installed. The Shell returns 100ns ticks, which converts to
/// `Duration` without floating-point rounding.
pub fn media_duration(media_path: &Path) -> Option<Duration> {
    if !media_path.is_file() {
        return None;
    }
    let com = initialize_com()?;
    let result = try_media_duration(media_path);
    drop(com);
    result
}

fn try_media_duration(media_path: &Path) -> Option<Duration> {
    let wide: Vec<u16> = media_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated and valid for the duration of the call;
    // COM has been initialized by `media_duration` on this thread.
    let item: IShellItem2 =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    // SAFETY: the property key is static and the COM interface is valid.
    let ticks = unsafe { item.GetUInt64(&PKEY_MEDIA_DURATION) }.ok()?;
    if ticks == 0 {
        return None;
    }
    // 10,000,000 ticks per second, each tick is 100ns.
    Some(Duration::new(
        ticks / 10_000_000,
        ((ticks % 10_000_000) * 100) as u32,
    ))
}

fn try_save_thumbnail(media_path: &Path, destination: &Path) -> bool {
    let wide: Vec<u16> = media_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated and valid for the duration of the call;
    // COM has been initialized by the caller for this thread.
    let factory: IShellItemImageFactory =
        match unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) } {
            Ok(factory) => factory,
            Err(_) => return false,
        };
    let flags = SIIGBF(SIIGBF_THUMBNAILONLY.0 | SIIGBF_BIGGERSIZEOK.0);
    // SAFETY: `factory` is a valid COM interface and the SIZE is by value.
    let hbitmap = match unsafe {
        factory.GetImage(
            SIZE {
                cx: THUMBNAIL_WIDTH,
                cy: THUMBNAIL_HEIGHT,
            },
            flags,
        )
    } {
        Ok(bitmap) => bitmap,
        Err(_) => return false,
    };
    let bytes = bitmap_to_bmp_bytes(hbitmap);
    // SAFETY: `hbitmap` is an owned HBITMAP returned by GetImage and is no
    // longer used after this call.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(hbitmap.0));
    }
    let Some(bytes) = bytes else {
        return false;
    };

    let Some(parent) = destination.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let part = destination.with_extension("part.bmp");
    if fs::write(&part, &bytes).is_err() {
        let _ = fs::remove_file(&part);
        return false;
    }
    if fs::rename(&part, destination).is_err() {
        let _ = fs::remove_file(&part);
        return false;
    }
    true
}

fn bitmap_to_bmp_bytes(hbitmap: windows::Win32::Graphics::Gdi::HBITMAP) -> Option<Vec<u8>> {
    let mut bitmap = BITMAP::default();
    // SAFETY: `bitmap` is a valid writable BITMAP and `hbitmap` is an owned
    // GDI bitmap from the Shell interface.
    let copied = unsafe {
        GetObjectW(
            HGDIOBJ(hbitmap.0),
            size_of::<BITMAP>() as i32,
            Some((&mut bitmap as *mut BITMAP).cast::<c_void>()),
        )
    };
    if copied == 0
        || bitmap.bmWidth <= 0
        || bitmap.bmHeight <= 0
        || bitmap.bmWidth > MAX_BITMAP_DIMENSION
        || bitmap.bmHeight > MAX_BITMAP_DIMENSION
    {
        return None;
    }
    let width = bitmap.bmWidth;
    let height = bitmap.bmHeight;
    let stride = ((width * 3 + 3) / 4) * 4;
    let pixel_bytes = (stride as usize).checked_mul(height as usize)?;

    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: height,
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB.0,
            biSizeImage: pixel_bytes as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: null HWND requests the screen DC; paired with ReleaseDC below.
    let device_context: HDC = unsafe { GetDC(None) };
    if device_context.0.is_null() {
        return None;
    }
    let mut pixels = vec![0u8; pixel_bytes];
    // SAFETY: the BITMAPINFO is initialized for 24-bit BI_RGB; `pixels` has
    // the stride * height bytes GetDIBits writes for this bitmap.
    let copied_lines = unsafe {
        GetDIBits(
            device_context,
            hbitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast::<c_void>()),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    // SAFETY: `device_context` came from GetDC(None) and is released once.
    unsafe {
        ReleaseDC(None, device_context);
    }
    if copied_lines == 0 {
        return None;
    }

    let file_size = BMP_FILE_HEADER + BMP_INFO_HEADER + pixels.len() as u32;
    let pixel_offset = BMP_FILE_HEADER + BMP_INFO_HEADER;
    let mut output = Vec::with_capacity(file_size as usize);
    output.extend_from_slice(b"BM");
    output.extend_from_slice(&file_size.to_le_bytes());
    output.extend_from_slice(&[0u8; 4]);
    output.extend_from_slice(&pixel_offset.to_le_bytes());
    output.extend_from_slice(&BMP_INFO_HEADER.to_le_bytes());
    output.extend_from_slice(&width.to_le_bytes());
    output.extend_from_slice(&height.to_le_bytes());
    output.extend_from_slice(&1u16.to_le_bytes());
    output.extend_from_slice(&24u16.to_le_bytes());
    output.extend_from_slice(&BI_RGB.0.to_le_bytes());
    output.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    output.extend_from_slice(&[0u8; 16]);
    output.extend_from_slice(&pixels);
    (output.len() == file_size as usize).then_some(output)
}
