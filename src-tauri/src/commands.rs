use std::io;
use std::path::PathBuf;

use ares_detect::Finding;
use ares_policy::{Choice, Target};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::account;
use crate::alerts::{self, Action, Alert};
use crate::apps::{self, App, AppId, Protection};
use crate::config;
use crate::conversations::{self, Cache, Items, Sessions, Text};
use crate::counter::{self, Replaced};
use crate::files;
use crate::menu_bar;
use crate::paths;
use crate::policy::{self, Places, Policy};
use crate::real::{self, Real};
use crate::reveal::{self, Revealed};
use crate::skills::{self, Content, Detail, Item, Library, Mode, Skills};
use crate::tokens;
use crate::traffic::{Now, Traffic, Viewer};

const MAX_LISTED: usize = 200;
const NO_HOME: &str = "Ares AI could not find your home folder.";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    protection: Protection,
    blocking: bool,
    masking: bool,
    replaces: bool,
    /// How many public numbers are replaced because the user called them real.
    real_values: usize,
    messages: bool,
    claude_found: bool,
    hooks_disabled: bool,
}

#[tauri::command(async)]
pub fn get_status() -> Result<Status, String> {
    let dir = data_dir()?;
    let config = config::load(&dir).map_err(storage_error)?;
    let places = places()?;
    let state = apps::inspect(AppId::Claude, &places, &current_exe()?);
    let state = state.map_err(|e| e.to_string())?;
    Ok(Status {
        protection: state.protection,
        blocking: config.blocking,
        masking: config.masking,
        replaces: config.replaces,
        real_values: Real::load(&dir).len(),
        messages: config.messages,
        claude_found: places.claude.is_dir(),
        hooks_disabled: state.hooks_disabled,
    })
}

#[tauri::command(async)]
pub fn set_protection(on: bool) -> Result<Status, String> {
    let result = match on {
        true => apps::install(AppId::Claude, &places()?, &current_exe()?),
        false => apps::uninstall(AppId::Claude, &places()?),
    };
    result.map_err(|error| error.to_string())?;
    menu_bar::refresh_after_change();
    get_status()
}

#[tauri::command(async)]
pub fn list_apps() -> Result<Vec<App>, String> {
    Ok(apps::list(&places()?, &current_exe()?))
}

#[tauri::command(async)]
pub fn set_app_protection(ids: Vec<AppId>, on: bool) -> Result<Vec<App>, String> {
    let exe = current_exe()?;
    let apps = apps::set_protection(&ids, on, &places()?, &exe);
    menu_bar::refresh_after_change();
    Ok(apps)
}

#[tauri::command(async)]
pub fn show_app_settings(id: AppId) -> Result<(), String> {
    let result = apps::show_settings(id, &places()?);
    result.map_err(|error| format!("Ares AI could not open Finder: {error}"))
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
pub fn set_replaces(on: bool) -> Result<Status, String> {
    config::set_replaces(&data_dir()?, on).map_err(storage_error)?;
    get_status()
}

#[tauri::command(async)]
pub fn set_messages(on: bool) -> Result<Status, String> {
    config::update(&data_dir()?, |config| config.messages = on).map_err(storage_error)?;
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
    policy::reset_damaged(&dir).map_err(storage_error)?;
    skills::reset_damaged(&dir).map_err(storage_error)?;
    menu_bar::refresh();
    Ok(())
}

#[tauri::command(async)]
pub fn list_skills(library: State<'_, Library>) -> Result<Skills, String> {
    let places = places()?;
    let permit = ares_license::permit(&places.data);
    library.list(&places, &permit).map_err(skills_error)
}

/// For the moment when the user sees the list. From then on, new skills matter too. This is not
/// a part of `list_skills`, because the interface also loads the list in the background.
#[tauri::command(async)]
pub fn open_skills() -> Result<(), String> {
    let data = data_dir()?;
    let config = config::load(&data).map_err(storage_error)?;
    if config.skills_opened {
        return Ok(());
    }
    config::update(&data, |config| config.skills_opened = true).map_err(storage_error)
}

#[tauri::command(async)]
pub fn scan_skills(app: AppHandle) -> Result<(), String> {
    skills::scan_now(app, places()?).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn get_skill(library: State<'_, Library>, id: String) -> Result<Detail, String> {
    let detail = library.detail(&places()?, &id).map_err(skills_error)?;
    open_skills()?;
    Ok(detail)
}

#[tauri::command(async)]
pub fn read_skill_file(
    library: State<'_, Library>,
    id: String,
    path: String,
) -> Result<Content, String> {
    library.read_file(&id, &path).map_err(skills_error)
}

#[tauri::command(async)]
pub fn approve_skills(
    app: AppHandle,
    library: State<'_, Library>,
    items: Vec<Item>,
) -> Result<Skills, String> {
    let places = places()?;
    library.approve(&places, items).map_err(skills_error)?;
    if config::load(&places.data).is_ok_and(|config| config.share_approvals) {
        account::share_approvals(&app);
    }
    menu_bar::refresh();
    list_skills(library)
}

#[tauri::command(async)]
pub fn set_skill_mode(library: State<'_, Library>, mode: Mode) -> Result<Skills, String> {
    let is_block = mode == Mode::Block;
    let changed = config::update(&data_dir()?, |config| {
        config.skill_block = is_block;
        config.skills_opened = true;
    });
    changed.map_err(storage_error)?;
    list_skills(library)
}

#[tauri::command(async)]
pub fn set_skill_checks(library: State<'_, Library>, on: bool) -> Result<Skills, String> {
    config::update(&data_dir()?, |config| config.skill_checks = on).map_err(storage_error)?;
    list_skills(library)
}

/// Off takes back what this Mac has sent.
#[tauri::command(async)]
pub fn set_share_approvals(
    app: AppHandle,
    library: State<'_, Library>,
    on: bool,
) -> Result<Skills, String> {
    config::update(&data_dir()?, |config| config.share_approvals = on).map_err(storage_error)?;
    account::share_approvals(&app);
    list_skills(library)
}

#[tauri::command(async)]
pub fn turn_off_skill(
    library: State<'_, Library>,
    id: String,
    off: bool,
) -> Result<Skills, String> {
    let result = library.turn_off(&places()?, &id, off);
    result.map_err(skills_error)?;
    menu_bar::refresh();
    list_skills(library)
}

/// What the AI tools have sent and received since the last call.
#[tauri::command(async)]
pub fn get_traffic(traffic: State<'_, Traffic>) -> Result<Now, String> {
    let claude = paths::claude_dir().ok_or(NO_HOME)?;
    let now = traffic.now(Viewer::Window, &claude);
    now.map_err(|error| format!("Ares AI could not measure the traffic: {error}"))
}

/// The sessions of the AI tools that are open, or were used in the last day.
#[tauri::command(async)]
pub fn list_sessions(cache: State<'_, Cache>) -> Result<Sessions, String> {
    Ok(conversations::list(&places()?, &cache))
}

/// What a session has sent to the provider. `None` when there is no conversation.
#[tauri::command(async)]
pub fn list_sent(app: AppId, id: String) -> Result<Option<Items>, String> {
    conversations::items(&places()?, app, &id).map_err(conversation_error)
}

/// One text that was sent, without the sensitive values in it.
#[tauri::command(async)]
pub fn read_sent(app: AppId, id: String, item: String) -> Result<Option<Text>, String> {
    conversations::text(&places()?, app, &id, &item).map_err(conversation_error)
}

#[tauri::command(async)]
pub fn list_alerts() -> Result<Vec<Alert>, String> {
    alerts::list(&data_dir()?, MAX_LISTED).map_err(storage_error)
}

/// The values of an alert, for the user to look at. They are read now and never stored.
#[tauri::command(async)]
pub fn reveal_values(id: String) -> Result<Vec<Revealed>, String> {
    let alerts = alerts::list(&data_dir()?, MAX_LISTED).map_err(storage_error)?;
    let alert = alerts.iter().find(|alert| alert.id == id);
    let alert = alert.ok_or("This alert is no longer there.")?;
    if alert.action == Action::Masked {
        return reveal::replaced(&data_dir()?, alert)
            .map_err(|error| format!("Ares AI could not read the file: {error}"));
    }
    let claude = paths::claude_dir().ok_or(NO_HOME)?;
    reveal::values(&claude, alert).map_err(conversation_error)
}

/// The user says that the values of an alert are real, or takes that back. Returns false when some
/// of its public numbers can't be replaced from now on.
#[tauri::command(async)]
pub fn set_real(id: String, on: bool) -> Result<bool, String> {
    let dir = data_dir()?;
    if !on {
        return real::forget(&dir, &id)
            .map(|()| true)
            .map_err(storage_error);
    }
    let alerts = alerts::list(&dir, MAX_LISTED).map_err(storage_error)?;
    let alert = alerts.iter().find(|alert| alert.id == id);
    let alert = alert.ok_or("This alert is no longer there.")?;
    let claude = paths::claude_dir().ok_or(NO_HOME)?;
    real::remember(&dir, alert, || reveal::public_values(&claude, alert)).map_err(storage_error)
}

#[tauri::command(async)]
pub fn forget_real_values() -> Result<Status, String> {
    real::forget_all(&data_dir()?).map_err(storage_error)?;
    get_status()
}

#[tauri::command(async)]
pub fn count_replaced() -> Result<Replaced, String> {
    counter::replaced(&data_dir()?).map_err(storage_error)
}

#[tauri::command(async)]
pub fn clear_alerts() -> Result<(), String> {
    alerts::clear(&data_dir()?).map_err(storage_error)
}

#[tauri::command(async)]
pub fn mark_alerts_done(ids: Vec<String>) -> Result<(), String> {
    alerts::mark_done(&data_dir()?, ids).map_err(storage_error)?;
    menu_bar::refresh();
    Ok(())
}

/// The kinds of tokens that `open_token_page` knows.
#[tauri::command(async)]
pub fn token_pages() -> Vec<String> {
    tokens::kinds()
}

#[tauri::command(async)]
pub fn open_token_page(kind: String) -> Result<(), String> {
    let url = tokens::page(&kind);
    let url = url.ok_or("Ares AI knows no page for this kind of token.")?;
    tokens::open(url).map_err(|e| format!("Ares AI could not open {url}: {e}"))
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

fn current_exe() -> Result<PathBuf, String> {
    paths::program().map_err(|_| "Ares AI could not find its own location.".to_owned())
}

fn conversation_error(error: io::Error) -> String {
    format!("Ares AI could not read the conversation: {error}")
}

fn policy_error(error: policy::Error) -> String {
    match error {
        policy::Error::Io(error) => storage_error(error),
        other => other.to_string(),
    }
}

fn skills_error(error: skills::Error) -> String {
    match error {
        skills::Error::Io(error) => storage_error(error),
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
