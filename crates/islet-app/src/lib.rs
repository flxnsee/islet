//! Islet desktop app: Tauri shell, window management and IPC.

mod accent;
mod apps;
mod autostart;
mod battery;
mod clean_up;
mod cover;
mod dock;
mod folders;
mod fullscreen;
mod hit_area;
mod launcher;
mod level;
mod look;
mod lyrics;
mod media;
mod notifications;
mod preview;
mod privacy;
mod quick;
mod settings;
mod settings_window;
mod shortcut;
mod status;
mod system;
mod taskbar;
mod theme;
mod timer;
mod tray;
mod tray_icons;
mod update;
mod webview;
mod whats_new;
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
    let searched = islet_windows::dll::search_system_only();
    init_tracing();
    if let Err(err) = searched {
        tracing::warn!(error = %err, "dlls are also looked for next to islet");
    }
    install_crypto_provider();
    let context = tauri::generate_context!();
    if clean_up::requested(std::env::args_os().skip(1)) {
        clean_up::run(&context.config().identifier);
        return Ok(());
    }
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting islet");
    folders::announce();

    tauri::Builder::default()
        // Registered first, so a second copy quits before it touches the
        // taskbar: two copies would both hide it and restore it. The copy
        // already running opens its settings instead, to show it is there.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tracing::info!("islet is already running, opening its settings");
            tauri::async_runtime::spawn(settings_window::open_settings(app.clone()));
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(hit_area::LastHitArea::default())
        .manage(media::Media::default())
        .manage(lyrics::LyricsState::default())
        .manage(accent::WindowsAccent::default())
        .manage(battery::Battery::default())
        .manage(level::Levels::default())
        .manage(fullscreen::Fullscreen::default())
        .manage(cover::Cover::default())
        .manage(timer::Timers::default())
        .manage(privacy::Privacy::default())
        .manage(apps::Apps::default())
        .manage(launcher::Launcher::default())
        .manage(shortcut::Shortcut::default())
        .manage(status::Status::default())
        .manage(preview::Previews::default())
        .manage(tray_icons::TrayIcons::default())
        .manage(system::RecentFiles::default())
        .manage(notifications::Notifications::default())
        .manage(update::Updates::default())
        .manage(whats_new::WhatsNew::default())
        .invoke_handler(tauri::generate_handler![
            accent::accent_state,
            hit_area::set_hit_area,
            media::media_state,
            media::media_command,
            lyrics::lyrics_state,
            battery::battery_state,
            cover::cover_state,
            timer::timer_state,
            timer::timer_command,
            privacy::privacy_state,
            apps::apps_state,
            apps::apps_command,
            apps::end_app,
            apps::app_icon,
            preview::set_previews,
            launcher::launcher_apps,
            launcher::launcher_launch,
            launcher::launcher_focus,
            launcher::launcher_memory,
            launcher::launcher_remember,
            shortcut::shortcut_state,
            status::status_state,
            tray_icons::tray_state,
            tray_icons::tray_click,
            quick::quick_state,
            quick::quick_command,
            quick::wifi_networks,
            quick::wifi_connect,
            notifications::notifications_state,
            notifications::dismiss_notification,
            notifications::open_notification,
            system::open_tool,
            system::power,
            system::input_languages,
            system::set_input_language,
            system::recent_files,
            system::open_recent,
            theme::theme_state,
            theme::theme_list,
            theme::open_themes_folder,
            settings::settings_state,
            settings::change_settings,
            autostart::autostart_state,
            autostart::set_autostart,
            autostart::open_startup_apps,
            settings_window::open_settings,
            settings_window::show_settings,
            update::update_state,
            update::check_for_update,
            update::install_update,
            whats_new::whats_new,
            whats_new::open_release_notes,
            window::quit,
        ])
        .setup(|app| {
            // Before the settings are read, which writes them on a first run.
            whats_new::start(app.handle());
            let config = settings::Config::load(app.handle());
            app.manage(theme::Themes::new(app.handle(), &config));
            app.manage(config);
            window::show_island(app.handle())?;
            accent::start(app.handle());
            // Before media, so it hears about the first song.
            lyrics::start(app.handle());
            media::start(app.handle());
            battery::start(app.handle());
            level::start(app.handle());
            timer::start(app.handle());
            privacy::start(app.handle());
            apps::start(app.handle());
            launcher::start(app.handle());
            shortcut::refresh(app.handle());
            status::start(app.handle());
            autostart::start();
            taskbar::start(app.handle(), &app.state::<settings::Config>());
            tray::refresh(app.handle());
            tray_icons::refresh(app.handle());
            update::start(app.handle());
            notifications::start(app.handle());
            Ok(())
        })
        .build(context)
        .context("failed to build the tauri application")?
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // The taskbar first, while the tray window still passes
                // the taskbar's messages on (see `tray_icons::end`).
                taskbar::end();
                dock::end();
                tray_icons::end(app);
            }
        });
    Ok(())
}

/// Gives HTTPS its crypto. reqwest is built without a provider of its
/// own, and building a client without one panics, which ends Islet. The
/// updater installs ring before its own requests, but Islet's other
/// requests may come first, or with update checks off, alone.
fn install_crypto_provider() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // Fails only if another thread installed one meanwhile, which is
        // just as good. Ring is deprecated for lacking post-quantum key
        // exchange, which plain lookups such as these do not need; it is
        // the provider the updater installs, and aws-lc-rs would add a
        // large native build.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // `try_init` only fails if a global subscriber is already set, which is harmless.
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}
