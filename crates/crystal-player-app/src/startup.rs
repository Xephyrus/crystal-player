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
                title: Some(APP_WINDOW_TITLE.into()),
                appears_transparent: false,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            focus: true,
            show: true,
            ..Default::default()
        },
        |window, cx| {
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
