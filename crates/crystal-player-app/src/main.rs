//! Crystal Player application entry point.

mod startup;

use tracing_subscriber::EnvFilter;

fn main() {
    init_tracing();
    tracing::info!("starting Crystal Player");
    let startup_paths = startup::startup_paths_from_args(std::env::args_os().skip(1));

    gpui_platform::application().run(|cx| {
        startup::open_main_window(cx, startup_paths);
    });
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "info,crystal_player_app=debug,crystal_player_ui=debug,crystal_player_application=debug,crystal_player_engine=debug",
        )
    });

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}
