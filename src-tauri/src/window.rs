//! The main window comes and goes; Roost itself stays in the menu bar.

use std::sync::Arc;

use tauri::{ActivationPolicy, AppHandle, Manager};

use crate::hub::Hub;

const MAIN: &str = "main";

pub fn show(app: &AppHandle) {
    // Back in the Dock and the app switcher for as long as there is a window.
    let _ = app.set_activation_policy(ActivationPolicy::Regular);
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    app.state::<Arc<Hub>>().attend(true);
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.hide();
    }
    let _ = app.set_activation_policy(ActivationPolicy::Accessory);
    app.state::<Arc<Hub>>().attend(false);
}
