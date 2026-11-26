//! The menu bar icon: every connection with a switch, and a way back to the window.

use std::sync::Arc;

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry, include_image};

use crate::hub::{Hub, Overview, Phase};
use crate::window;

const RESTING: Image<'static> = include_image!("icons/tray.png");
/// Shown while at least one connection is up.
const CONNECTED: Image<'static> = include_image!("icons/tray-connected.png");

const OPEN: &str = "open";
const QUIT: &str = "quit";

pub struct Tray {
    app: AppHandle,
    icon: TrayIcon,
    /// What the menu lists now, to leave it alone while nothing in it changes.
    lines: Vec<Line>,
}

type Line = (u16, String, Phase);

impl Tray {
    pub fn new(app: &AppHandle) -> tauri::Result<Self> {
        let icon = TrayIconBuilder::new()
            .icon(RESTING)
            .icon_as_template(true)
            .menu(&menu(app, &[])?)
            .on_menu_event(pick)
            .build(app)?;
        Ok(Self {
            app: app.clone(),
            icon,
            lines: Vec::new(),
        })
    }

    pub fn show(&mut self, overview: &Overview) {
        let lines: Vec<Line> = overview
            .phases()
            .map(|(id, name, phase)| (id, name.to_owned(), phase))
            .collect();
        if lines == self.lines {
            return;
        }
        let connected = lines.iter().any(|(.., phase)| *phase == Phase::Connected);
        let drawn = menu(&self.app, &lines).and_then(|menu| {
            self.icon.set_menu(Some(menu))?;
            self.icon
                .set_icon(Some(if connected { CONNECTED } else { RESTING }))?;
            self.icon.set_icon_as_template(true)
        });
        // Left unrecorded when it failed, so the next change tries again.
        if drawn.is_ok() {
            self.lines = lines;
        }
    }
}

fn menu(app: &AppHandle, lines: &[Line]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for (id, name, phase) in lines {
        let label = match phase {
            Phase::Connecting | Phase::AwaitingSignIn => format!("{name}: connecting…"),
            Phase::Disconnecting => format!("{name}: disconnecting…"),
            Phase::Failed => format!("{name}: failed"),
            Phase::NotRunning => format!("{name}: not running"),
            Phase::SignedOut | Phase::SessionExpired | Phase::Disconnected | Phase::Connected => {
                name.clone()
            }
        };
        let (enabled, checked) = (*phase != Phase::NotRunning, *phase == Phase::Connected);
        menu.append(&CheckMenuItem::with_id(
            app,
            id.to_string(),
            label,
            enabled,
            checked,
            None::<&str>,
        )?)?;
    }
    if !lines.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        OPEN,
        "Open Roost",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        QUIT,
        "Quit Roost",
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

fn pick(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        OPEN => window::show(app),
        QUIT => app.exit(0),
        connection => {
            let Ok(id) = connection.parse() else {
                return;
            };
            let hub = app.state::<Arc<Hub>>().inner().clone();
            // The hub starts its work on the async runtime, and this is the main thread.
            tauri::async_runtime::spawn(async move {
                let _ = hub.toggle(id);
            });
        }
    }
}
