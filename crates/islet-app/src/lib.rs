//! Islet desktop app: Tauri shell, window management and IPC.

mod hit_area;
mod window;

use anyhow::Context as _;
use tracing_subscriber::EnvFilter;

/// Initializes logging and runs the Tauri application until it exits.
///
/// # Errors
///
/// Returns an error if the Tauri runtime fails to start.
pub fn run() -> anyhow::Result<()> {
    init_tracing();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting islet");

    tauri::Builder::default()
        .manage(hit_area::LastHitArea::default())
        .invoke_handler(tauri::generate_handler![hit_area::set_hit_area])
        .setup(|app| {
            window::show_island(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .context("failed to run the tauri application")
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // `try_init` only fails if a global subscriber is already set, which is harmless.
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}
