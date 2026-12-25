use std::time::Duration;
use std::{io, thread};

use ares_license::{Feature, Permit};
use tauri::{AppHandle, Emitter, Manager};

use super::library::{Library, News};
use crate::alerts::{self, Alert};
use crate::policy::Places;

const CHANGED_EVENT: &str = "skills-changed";
const PAUSE: Duration = Duration::from_secs(60);

/// Scans now and then every minute. A scan without changes only asks for the state of each file.
/// The license is read each time, so scanning stops and starts again with it.
pub fn spawn(app: AppHandle, places: Places) -> io::Result<()> {
    let watcher = thread::Builder::new().name("skill-watcher".to_owned());
    watcher.spawn(move || watch(&app, &places))?;
    Ok(())
}

fn watch(app: &AppHandle, places: &Places) {
    loop {
        scan(app, places, false);
        thread::sleep(PAUSE);
    }
}

/// Scans in the background because the user asked for it.
pub fn scan_now(app: AppHandle, places: Places) -> io::Result<()> {
    let scanner = thread::Builder::new().name("skill-scanner".to_owned());
    scanner.spawn(move || scan(&app, &places, true))?;
    Ok(())
}

pub fn may_scan(permit: &Permit) -> bool {
    permit.allows(Feature::SkillScanner)
}

fn scan(app: &AppHandle, places: &Places, is_requested: bool) {
    if !may_scan(&ares_license::permit(&places.data)) {
        if is_requested {
            let _ = app.emit(CHANGED_EVENT, ());
        }
        return;
    }
    let library = app.state::<Library>();
    if !library.start_scan() {
        return;
    }
    if is_requested {
        let _ = app.emit(CHANGED_EVENT, ());
    }
    let news = library.scan(places);
    library.end_scan();
    if is_requested || news.is_some() {
        let _ = app.emit(CHANGED_EVENT, ());
    }
    for News { name, reason, app } in news.unwrap_or_default() {
        let _ = alerts::append(&places.data, &Alert::about_skill(&name, reason, app));
    }
}
