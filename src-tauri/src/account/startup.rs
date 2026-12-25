use std::path::PathBuf;

use serde::Serialize;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Runtime};
use tauri_plugin_autostart::{Builder, ManagerExt};

use crate::{config, paths};

const AT_LOGIN: &str = "--at-login";

/// Whether Ares AI starts at login. It is off until the user agrees.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Startup {
    at_login: bool,
    asked: bool,
}

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new().arg(AT_LOGIN).build()
}

/// Then the window stays closed, and only the menu bar shows Ares AI.
pub fn was_started_at_login() -> bool {
    std::env::args().any(|arg| arg == AT_LOGIN)
}

/// Writes the entry again, because the app may have moved since.
pub fn repair(app: &AppHandle) {
    let login = app.autolaunch();
    if !cfg!(debug_assertions) && login.is_enabled().unwrap_or_default() {
        let _ = login.enable();
    }
}

#[tauri::command(async)]
pub fn get_startup(app: AppHandle) -> Result<Startup, String> {
    let config = config::load(&data_dir()?).map_err(|e| e.to_string())?;
    let at_login = app.autolaunch().is_enabled().map_err(|e| e.to_string())?;
    Ok(Startup {
        at_login,
        asked: config.startup_asked,
    })
}

#[tauri::command(async)]
pub fn set_startup(app: AppHandle, at_login: bool) -> Result<Startup, String> {
    let login = app.autolaunch();
    let changed = match at_login {
        true => login.enable(),
        false => login.disable(),
    };
    changed.map_err(|e| format!("Ares AI could not change what starts at login: {e}"))?;
    let saved = config::update(&data_dir()?, |config| config.startup_asked = true);
    saved.map_err(|e| e.to_string())?;
    get_startup(app)
}

fn data_dir() -> Result<PathBuf, String> {
    let dir = paths::data_dir();
    dir.ok_or_else(|| "Ares AI could not find your home folder.".to_owned())
}
