//! What the window can ask for. All but the version, the start at login and the
//! update is handed straight over to the hub.

use std::sync::Arc;

use roost_netbird::Settings;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::hub::{Hub, Overview};
use crate::login;

type Done<T = ()> = Result<T, String>;

#[tauri::command]
pub async fn overview(hub: State<'_, Arc<Hub>>) -> Done<Overview> {
    Ok(hub.refresh().await)
}

#[tauri::command]
pub async fn install_helper(hub: State<'_, Arc<Hub>>) -> Done {
    hub.install().await
}

#[tauri::command]
pub async fn uninstall_helper(hub: State<'_, Arc<Hub>>) -> Done {
    hub.uninstall().await
}

/// Answers with the new connection's id.
#[tauri::command]
pub async fn add_connection(
    hub: State<'_, Arc<Hub>>,
    name: String,
    management_url: String,
) -> Done<u16> {
    hub.add(name, management_url).await
}

#[tauri::command]
pub async fn remove_connection(hub: State<'_, Arc<Hub>>, id: u16) -> Done {
    hub.remove(id).await
}

#[tauri::command]
pub async fn set_domains(hub: State<'_, Arc<Hub>>, id: u16, domains: Vec<String>) -> Done {
    hub.set_domains(id, domains).await
}

#[tauri::command]
pub async fn connect(hub: State<'_, Arc<Hub>>, id: u16, setup_key: Option<String>) -> Done {
    hub.connect(id, setup_key)
}

#[tauri::command]
pub async fn disconnect(hub: State<'_, Arc<Hub>>, id: u16) -> Done {
    hub.disconnect(id)
}

#[tauri::command]
pub async fn sign_out(hub: State<'_, Arc<Hub>>, id: u16) -> Done {
    hub.sign_out(id)
}

#[tauri::command]
pub async fn route(hub: State<'_, Arc<Hub>>, id: u16, network: String, selected: bool) -> Done {
    hub.route(id, &network, selected).await
}

#[tauri::command]
pub async fn settings(hub: State<'_, Arc<Hub>>, id: u16) -> Done<Settings> {
    hub.settings(id).await
}

#[tauri::command]
pub async fn configure(hub: State<'_, Arc<Hub>>, id: u16, settings: Settings) -> Done<bool> {
    hub.configure(id, &settings).await
}

#[tauri::command]
pub async fn set_pre_shared_key(hub: State<'_, Arc<Hub>>, id: u16, key: String) -> Done {
    hub.pre_share(id, &key).await
}

/// Whether Roost opens when the user logs in.
#[tauri::command]
pub fn opens_at_login() -> bool {
    login::enabled()
}

#[tauri::command]
pub fn open_at_login(on: bool) -> Done {
    login::set(on).map_err(|error| error.to_string())
}

/// The version of a newer Roost, when one has been released.
#[tauri::command]
pub async fn newer(app: AppHandle) -> Done<Option<String>> {
    Ok(latest(&app).await?.map(|update| update.version))
}

/// Puts the newer Roost in the place of this one and opens it, so an answer
/// means that nothing was done.
#[tauri::command]
pub async fn update(app: AppHandle) -> Done {
    let Some(update) = latest(&app).await? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|error| error.to_string())?;
    app.restart()
}

/// The latest release, when it is newer than the app that is running.
async fn latest(app: &AppHandle) -> Done<Option<Update>> {
    let updater = app.updater().map_err(|error| error.to_string())?;
    updater.check().await.map_err(|error| error.to_string())
}

/// The version of the app that is running.
#[tauri::command]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
