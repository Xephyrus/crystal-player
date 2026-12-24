//! Application startup and dependency assembly.

use crystal_player_common::{APP_NAME, APP_WINDOW_TITLE};
use crystal_player_ui::AppShell;
use crystal_player_ui::theme::{WINDOW_HEIGHT, WINDOW_WIDTH};
use gpui::{
    App, AppContext, Bounds, Focusable, WindowBounds, WindowOptions, point, prelude::*, px, size,
};
use tracing::info;

/// Opens the main Crystal Player window.
pub fn open_main_window(cx: &mut App) {
    info!(app = APP_NAME, "opening main window");

    AppShell::bind_keys(cx);

    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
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
            cx.new(|cx| {
                let shell = AppShell::new(cx);
                shell.focus_handle(cx).focus(window, cx);
                shell
            })
        },
    )
    .detach_and_log_err(cx);

    cx.activate(true);
}
