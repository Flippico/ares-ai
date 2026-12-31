//! Installs the version that an admin asked for, then starts Ares AI again.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{io, process, thread};

use ares_account::{Account, Keychain, OfferedUpdate};
use ares_license::{read_file, remove_file, replace_file};
use ares_update::{Problem, Release, Signed, bundle_of, install, release_key};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::{account, app, paths};

/// The mode in which a new version takes the key of this Mac from the old one.
pub const TAKE_KEY: &str = "take-key";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const FILE: &str = "updated.json";

/// The service offers the same update again with every change, also during the download.
static IS_BUSY: AtomicBool = AtomicBool::new(false);

/// What the old version leaves for the new one.
#[derive(Serialize, Deserialize)]
struct Updated {
    version: String,
    is_hidden: bool,
}

pub fn take_key() {
    let is_taken = Keychain::default().take_over(io::stdin()).is_ok();
    process::exit(i32::from(!is_taken));
}

/// Works in the background, so that the connection goes on.
pub fn start(app: &AppHandle, offered: OfferedUpdate) {
    // Until the first ping, the service doesn't know that this version already runs.
    if offered.version == VERSION || IS_BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    let updater = thread::Builder::new().name("updater".to_owned());
    let started = updater.spawn(move || {
        if let Some(account) = account::current(&app) {
            match run(&account, &offered) {
                Ok(()) => return restart(&app, offered.version),
                Err(problem) => {
                    let _ = account.session().report_update_failure(problem.code());
                }
            }
        }
        IS_BUSY.store(false, Ordering::Release);
    });
    if started.is_err() {
        IS_BUSY.store(false, Ordering::Release);
    }
}

fn run(account: &Account<Keychain>, offered: &OfferedUpdate) -> Result<(), Problem> {
    let key = release_key().ok_or(Problem::NotValid)?;
    let signed = Signed {
        version: &offered.version,
        sha256: &offered.sha256,
        size: offered.size,
        signature: &offered.signature,
    };
    let release = Release::check(signed, &key, VERSION)?;
    let program = std::env::current_exe().map_err(|_| Problem::Install)?;
    let bundle = bundle_of(&program).ok_or(Problem::NotWritable)?;
    let archive = account.session().download_update(release.size());
    let archive = archive.map_err(|_| Problem::Download)?;
    install(&release, &archive, &bundle, |new| {
        let mut new = Command::new(new);
        Keychain::default().hand_over(new.arg(TAKE_KEY)).is_ok()
    })
}

fn restart(app: &AppHandle, version: String) {
    let is_hidden = !app::is_main_window_open(app);
    if let Some(dir) = paths::data_dir() {
        let _ = save(&dir, &Updated { version, is_hidden });
    }
    app.request_restart();
}

/// After an update, says so and returns whether the window was hidden before.
pub fn finish(app: &AppHandle) -> Option<bool> {
    let updated = take(&paths::data_dir()?)?;
    let notification = app.notification().builder();
    let text = format!("Ares AI was updated to version {VERSION}.");
    let _ = notification.title("Ares AI").body(text).show();
    Some(updated.is_hidden)
}

fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn save(dir: &Path, updated: &Updated) -> io::Result<()> {
    replace_file(&file(dir), &serde_json::to_vec(updated)?)
}

/// Works once, and only in the version that was installed.
fn take(dir: &Path) -> Option<Updated> {
    let bytes = read_file(&file(dir)).ok()??;
    let _ = remove_file(&file(dir));
    let updated: Updated = serde_json::from_slice(&bytes).ok()?;
    (updated.version == VERSION).then_some(updated)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    fn saved(dir: &Path, version: &str) {
        let updated = Updated {
            version: version.to_owned(),
            is_hidden: true,
        };
        save(dir, &updated).unwrap();
    }

    #[test]
    fn says_once_that_it_was_updated() {
        let dir = tempdir().unwrap();
        assert!(take(dir.path()).is_none());
        saved(dir.path(), VERSION);
        assert!(take(dir.path()).is_some_and(|updated| updated.is_hidden));
        assert!(take(dir.path()).is_none());
        saved(dir.path(), "0.0.1");
        assert!(take(dir.path()).is_none(), "another version was started");
        assert!(!file(dir.path()).exists());
    }
}
