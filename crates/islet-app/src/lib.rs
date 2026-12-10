//! Islet desktop app: Tauri shell, window management and IPC.

mod apps;
mod autostart;
mod battery;
mod clean_up;
mod cover;
mod fullscreen;
mod hit_area;
mod launcher;
mod level;
mod media;
mod preview;
mod privacy;
mod settings;
mod settings_window;
mod status;
mod taskbar;
mod theme;
mod timer;
mod tray;
mod window;

use anyhow::Context as _;
use tauri::Manager as _;
use tracing_subscriber::EnvFilter;

/// Initializes logging and runs the Tauri application until it exits.
///
/// # Errors
///
/// Returns an error if the Tauri application cannot be built.
pub fn run() -> anyhow::Result<()> {
    init_tracing();
    let context = tauri::generate_context!();
    if clean_up::requested(std::env::args_os().skip(1)) {
        clean_up::run(&context.config().identifier);
        return Ok(());
    }
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting islet");

    tauri::Builder::default()
        .manage(hit_area::LastHitArea::default())
        .manage(media::Media::default())
        .manage(battery::Battery::default())
        .manage(level::Levels::default())
        .manage(fullscreen::Fullscreen::default())
        .manage(cover::Cover::default())
        .manage(timer::Timers::default())
        .manage(privacy::Privacy::default())
        .manage(apps::Apps::default())
        .manage(launcher::Launcher::default())
        .manage(status::Status::default())
        .manage(preview::Previews::default())
        .invoke_handler(tauri::generate_handler![
            hit_area::set_hit_area,
            media::media_state,
            media::media_command,
            battery::battery_state,
            cover::cover_state,
            timer::timer_state,
            timer::timer_command,
            privacy::privacy_state,
            apps::apps_state,
            apps::apps_command,
            apps::app_icon,
            preview::set_previews,
            launcher::launcher_apps,
            launcher::launcher_focus,
            launcher::open_start_menu,
            status::status_state,
            status::open_panel,
            theme::theme_state,
            theme::theme_list,
            theme::open_themes_folder,
            settings::settings_state,
            settings::change_settings,
            autostart::autostart_state,
            autostart::set_autostart,
            autostart::open_startup_apps,
            settings_window::open_settings,
            settings_window::fit_settings,
            window::quit,
        ])
        .setup(|app| {
            let config = settings::Config::load(app.handle());
            app.manage(theme::Themes::new(app.handle(), &config));
            app.manage(config);
            window::show_island(app.handle())?;
            media::start(app.handle());
            battery::start(app.handle());
            level::start(app.handle());
            timer::start(app.handle());
            privacy::start(app.handle());
            apps::start(app.handle());
            status::start(app.handle());
            autostart::start();
            taskbar::start(app.handle(), &app.state::<settings::Config>());
            tray::refresh(app.handle());
            Ok(())
        })
        .build(context)
        .context("failed to build the tauri application")?
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event {
                taskbar::end();
            }
        });
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // `try_init` only fails if a global subscriber is already set, which is harmless.
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}
