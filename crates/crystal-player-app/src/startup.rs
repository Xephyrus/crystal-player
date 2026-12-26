//! Application startup and dependency assembly.

use crystal_player_application::{AppSettings, AppState, WindowGeometry};
use crystal_player_common::{APP_NAME, APP_WINDOW_TITLE};
use crystal_player_domain::MediaLibrary;
use crystal_player_engine::create_default_engine;
use crystal_player_infrastructure::repositories::SqliteMediaLibrary;
use crystal_player_infrastructure::{FsLocalMediaMetadata, FsMediaScanner};
use crystal_player_ui::AppShell;
use crystal_player_ui::theme::{WINDOW_HEIGHT, WINDOW_WIDTH};
use gpui::{
    App, AppContext, Bounds, Focusable, Pixels, WindowBounds, WindowOptions, point, prelude::*, px,
    size,
};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::info;

/// Opens the main Crystal Player window.
pub fn open_main_window(cx: &mut App, startup_paths: Vec<PathBuf>) {
    info!(app = APP_NAME, "opening main window");

    AppShell::bind_keys(cx);

    let settings = AppSettings::load();
    let window_bounds = restored_window_bounds(&settings, cx);
    let state = assemble_app_state(settings);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(window_bounds),
            titlebar: Some(gpui::TitlebarOptions {
                // Client-drawn caption strip owns brand + min/max/close; leaving
                // `title` unset avoids an empty OS caption region on Windows.
                title: None,
                appears_transparent: true,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            // Prefer client-side chrome so our caption strip is the only source of
            // minimize / maximize / close (system buttons stay hidden on Windows).
            window_decorations: Some(gpui::WindowDecorations::Client),
            focus: true,
            show: true,
            is_minimizable: true,
            is_resizable: true,
            ..Default::default()
        },
        |window, cx| {
            window.set_window_title(APP_WINDOW_TITLE);
            let shell = cx.new(|cx| {
                let shell = AppShell::new(state, cx);
                shell.focus_handle(cx).focus(window, cx);
                shell
            });
            let weak = shell.downgrade();
            if !startup_paths.is_empty() {
                shell.update(cx, |shell, cx| {
                    shell.open_startup_paths(startup_paths, cx);
                });
            }
            window.on_window_should_close(cx, move |window, cx| {
                let _ = weak.update(cx, |shell, _| {
                    shell.record_window_for_persistence(window);
                });
                true
            });
            shell
        },
    )
    .detach_and_log_err(cx);

    cx.activate(true);
}

/// Composition root: concrete engine + dual SQLite lanes → injected `AppState`.
fn assemble_app_state(settings: AppSettings) -> AppState {
    let created = create_default_engine();
    // Two file connections (WAL) so the slow upsert lane does not hold the
    // same mutex as progress / session / favorite writes on the fast lane.
    let library_lanes = match (
        SqliteMediaLibrary::open_default(),
        SqliteMediaLibrary::open_default(),
    ) {
        (Ok(library), Ok(upsert_library)) => Ok((
            Arc::new(library) as Arc<dyn MediaLibrary>,
            Arc::new(upsert_library) as Arc<dyn MediaLibrary>,
        )),
        (Err(error), _) | (_, Err(error)) => Err(error),
    };
    AppState::bootstrap(
        created.engine,
        settings,
        library_lanes,
        Arc::new(FsMediaScanner),
        Arc::new(FsLocalMediaMetadata),
        created.startup_notice,
    )
}

const MIN_RESTORED_WIDTH: f32 = 640.0;
const MIN_RESTORED_HEIGHT: f32 = 480.0;

/// Uses saved bounds only when they are finite and can be clamped to a live
/// display's usable area; otherwise centers the default-size window.
fn restored_window_bounds(settings: &AppSettings, cx: &mut App) -> WindowBounds {
    let fallback = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    let Some(geometry) = settings.window_geometry else {
        return WindowBounds::Windowed(fallback);
    };
    let Some(visible) = display_for_geometry(&geometry, cx) else {
        return WindowBounds::Windowed(fallback);
    };
    let vx = f32::from(visible.origin.x);
    let vy = f32::from(visible.origin.y);
    let vw = f32::from(visible.size.width);
    let vh = f32::from(visible.size.height);
    if vw < 64.0 || vh < 64.0 {
        return WindowBounds::Windowed(fallback);
    }
    let width = geometry.width.clamp(MIN_RESTORED_WIDTH.min(vw), vw);
    let height = geometry.height.clamp(MIN_RESTORED_HEIGHT.min(vh), vh);
    let x = geometry.x.clamp(vx, vx + vw - width);
    let y = geometry.y.clamp(vy, vy + vh - height);
    let bounds = Bounds {
        origin: point(px(x), px(y)),
        size: size(px(width), px(height)),
    };
    if settings.window_maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

fn display_for_geometry(geometry: &WindowGeometry, cx: &mut App) -> Option<Bounds<Pixels>> {
    let displays: Vec<_> = cx
        .displays()
        .iter()
        .map(|display| display.visible_bounds())
        .collect();
    if let Some(visible) = displays.iter().copied().find(|visible| {
        let x = geometry.x + geometry.width / 2.0;
        let y = geometry.y + geometry.height / 2.0;
        let vx = f32::from(visible.origin.x);
        let vy = f32::from(visible.origin.y);
        let vw = f32::from(visible.size.width);
        let vh = f32::from(visible.size.height);
        x >= vx && x <= vx + vw && y >= vy && y <= vy + vh
    }) {
        return Some(visible);
    }
    cx.primary_display()
        .map(|display| display.visible_bounds())
        .or_else(|| displays.first().copied())
}

/// Collects positional file arguments for CLI / file-association launches.
/// Option-looking flags and the `--` separator itself are ignored; a following
/// path (for example `--open C:\Media\clip.mp4`) is still collected.
pub fn startup_paths_from_args(args: impl IntoIterator<Item = OsString>) -> Vec<PathBuf> {
    args.into_iter()
        .filter(|argument| !argument.to_string_lossy().starts_with('-'))
        .map(PathBuf::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_extract_positional_startup_paths_and_ignore_flags() {
        let args = vec![
            OsString::from("--open"),
            OsString::from(r"F:\Media\clip.mp4"),
            OsString::from("-v"),
            OsString::from("F:/Media/song.flac"),
        ];
        assert_eq!(
            startup_paths_from_args(args),
            vec![
                PathBuf::from(r"F:\Media\clip.mp4"),
                PathBuf::from("F:/Media/song.flac"),
            ]
        );
        assert!(startup_paths_from_args(Vec::<OsString>::new()).is_empty());
    }
}
