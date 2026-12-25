use std::io;
use std::path::PathBuf;

use ares_detect::Finding;
use ares_policy::{Choice, Target};
use serde::Serialize;

use crate::alerts::{self, Alert};
use crate::claude::{self, Protection};
use crate::config;
use crate::files;
use crate::paths;
use crate::policy::{self, Places, Policy};

const MAX_LISTED: usize = 200;
const NO_HOME: &str = "Ares AI could not find your home folder.";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    protection: Protection,
    blocking: bool,
    masking: bool,
    claude_found: bool,
    hooks_disabled: bool,
}

#[tauri::command(async)]
pub fn get_status() -> Result<Status, String> {
    let config = config::load(&data_dir()?).map_err(storage_error)?;
    let claude_dir = claude_dir()?;
    let state = claude::inspect(&claude_dir, &current_exe()?).map_err(|e| e.to_string())?;
    Ok(Status {
        protection: state.protection,
        blocking: config.blocking,
        masking: config.masking,
        claude_found: claude_dir.is_dir(),
        hooks_disabled: state.hooks_disabled,
    })
}

#[tauri::command(async)]
pub fn set_protection(on: bool) -> Result<Status, String> {
    let dir = claude_dir()?;
    let result = if on {
        claude::install(&dir, &current_exe()?)
    } else {
        claude::uninstall(&dir)
    };
    result.map_err(|e| e.to_string())?;
    get_status()
}

#[tauri::command(async)]
pub fn set_blocking(on: bool) -> Result<Status, String> {
    config::update(&data_dir()?, |config| config.blocking = on).map_err(storage_error)?;
    get_status()
}

#[tauri::command(async)]
pub fn set_masking(on: bool) -> Result<Status, String> {
    config::update(&data_dir()?, |config| config.masking = on).map_err(storage_error)?;
    get_status()
}

#[tauri::command(async)]
pub fn get_policy() -> Result<Policy, String> {
    policy::read(&places()?).map_err(policy_error)
}

#[tauri::command(async)]
pub fn set_policy_enabled(on: bool) -> Result<Policy, String> {
    config::update(&data_dir()?, |config| config.policy = on).map_err(storage_error)?;
    get_policy()
}

#[tauri::command(async)]
pub fn set_choice(target: Target, choice: Choice) -> Result<Policy, String> {
    policy::set_choice(&places()?, target, choice).map_err(policy_error)?;
    get_policy()
}

/// Replaces damaged settings and rules by safe ones, and keeps a copy of each damaged file.
#[tauri::command(async)]
pub fn reset_damaged() -> Result<(), String> {
    let dir = data_dir()?;
    config::reset_damaged(&dir).map_err(storage_error)?;
    policy::reset_damaged(&dir).map_err(storage_error)
}

#[tauri::command(async)]
pub fn list_alerts() -> Result<Vec<Alert>, String> {
    alerts::list(&data_dir()?, MAX_LISTED).map_err(storage_error)
}

#[tauri::command(async)]
pub fn clear_alerts() -> Result<(), String> {
    alerts::clear(&data_dir()?).map_err(storage_error)
}

#[tauri::command(async)]
pub fn check_text(text: String) -> Vec<Finding> {
    ares_detect::scan(&text)
}

fn data_dir() -> Result<PathBuf, String> {
    paths::data_dir().ok_or_else(|| NO_HOME.to_owned())
}

fn places() -> Result<Places, String> {
    Places::current(&data_dir()?).ok_or_else(|| NO_HOME.to_owned())
}

fn claude_dir() -> Result<PathBuf, String> {
    paths::claude_dir().ok_or_else(|| NO_HOME.to_owned())
}

fn current_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe();
    exe.map_err(|_| "Ares AI could not find its own location.".to_owned())
}

fn policy_error(error: policy::Error) -> String {
    match error {
        policy::Error::Io(error) => storage_error(error),
        other => other.to_string(),
    }
}

/// The interface offers a reset when the text starts with `damaged: `.
fn storage_error(error: io::Error) -> String {
    if files::is_damaged(&error) {
        return format!("damaged: {error}");
    }
    format!("Ares AI could not access its data folder: {error}")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn marks_only_damaged_files() {
        let dir = tempdir().unwrap();
        for file in ["config.json", "policy.json"] {
            let path = dir.path().join(file);
            fs::write(&path, "{").unwrap();
            let places = Places::current(dir.path()).unwrap();
            let text = policy::read(&places).map_err(policy_error).err().unwrap();
            assert!(text.starts_with("damaged: /"), "{text}");
            assert!(text.contains(file), "{text}");
            fs::remove_file(&path).unwrap();
        }
        let other = storage_error(io::ErrorKind::PermissionDenied.into());
        assert!(other.starts_with("Ares AI could not"));
    }
}
