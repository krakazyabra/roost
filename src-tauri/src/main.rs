//! Roost keeps several NetBird networks connected at once: a window to manage
//! them and a menu bar icon to switch them, over one NetBird daemon per network.

mod commands;
mod elevate;
mod hub;
mod login;
mod tray;
mod window;

use std::env;
use std::process::ExitCode;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tokio::sync::watch;

use crate::hub::{Hub, Overview};
use crate::tray::Tray;

/// How long the helper is left alone after it was not there to hear that Roost runs.
const RETRY: Duration = Duration::from_secs(1);

fn main() -> ExitCode {
    if let Some(done) = elevate::errand(env::args()) {
        return done;
    }
    // The agent opens Roost from where it was when it was written, and Roost may have moved since.
    if login::enabled() {
        let _ = login::set(true);
    }
    let hub = Hub::new();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(hub.clone())
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::install_helper,
            commands::uninstall_helper,
            commands::add_connection,
            commands::remove_connection,
            commands::set_domains,
            commands::connect,
            commands::disconnect,
            commands::sign_out,
            commands::route,
            commands::settings,
            commands::configure,
            commands::set_pre_shared_key,
            commands::opens_at_login,
            commands::open_at_login,
            commands::newer,
            commands::update,
            commands::version,
        ])
        .setup(move |app| {
            let tray = Tray::new(app.handle())?;
            // Opened at login, Roost stays in the menu bar until it is asked for.
            if env::args().any(|argument| argument == login::QUIET) {
                window::hide(app.handle());
            }
            tauri::async_runtime::spawn(mirror(app.handle().clone(), hub.subscribe(), tray));
            tauri::async_runtime::spawn(hub.clone().run());
            tauri::async_runtime::spawn(attend());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window leaves Roost in the menu bar.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window::hide(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("Roost could not start");
    app.run(|app, event| {
        // Opening the app again while it runs brings its window back.
        if let RunEvent::Reopen { .. } = event {
            window::show(app);
        }
    });
    ExitCode::SUCCESS
}

/// Tells the helper that Roost is running, and tells it again when the helper is
/// replaced. The connections are up only while it knows: it stops them when
/// Roost quits or dies.
async fn attend() {
    loop {
        if let Ok(attendance) = roost_helper::attend().await {
            attendance.lost().await;
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// Keeps the window and the tray showing what the hub knows.
async fn mirror(app: AppHandle, mut overview: watch::Receiver<Overview>, mut tray: Tray) {
    while overview.changed().await.is_ok() {
        let latest = overview.borrow_and_update().clone();
        let _ = app.emit("overview", &latest);
        tray.show(&latest);
    }
}
