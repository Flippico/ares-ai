use std::path::PathBuf;
use std::time::Duration;
use std::{io, thread};

use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

use crate::alerts::{self, Action, Alert};
use crate::tail::Tail;
use crate::{menu_bar, notice, paths};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
const KEEP: usize = 1000;
const MAX_EXCESS: usize = 200;

pub fn spawn(app: AppHandle, dir: PathBuf) -> io::Result<()> {
    let watcher = thread::Builder::new().name("alert-watcher".to_owned());
    watcher.spawn(move || watch(&app, Tail::new(dir)))?;
    Ok(())
}

fn watch(app: &AppHandle, mut tail: Tail) {
    let _ = tail.poll();
    loop {
        for alert in new_alerts(&mut tail) {
            announce(app, &alert);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn new_alerts(tail: &mut Tail) -> Vec<Alert> {
    let mut alerts = tail.poll().unwrap_or_default();
    if tail.excess(KEEP) > MAX_EXCESS {
        alerts.extend(tail.trim(KEEP).unwrap_or_default());
    }
    alerts
}

fn announce(app: &AppHandle, alert: &Alert) {
    let _ = app.emit("alert", alert);
    menu_bar::refresh();
    let is_stopped = matches!(alert.action, Action::Blocked | Action::Denied);
    if !is_stopped && alerts::is_quiet(&alert.findings) {
        return;
    }
    let notification = app.notification().builder();
    let shown = notification
        .title(notice::notification_title(alert))
        .body(notice::notification_body(alert))
        .show();
    if let (Ok(()), Some(dir)) = (shown, paths::data_dir()) {
        menu_bar::has_notified(&dir);
    }
}
