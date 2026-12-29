//! The icon in the menu bar, its menu, and the notification when protection stops.

mod news;
mod summary;
mod traffic;

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{io, thread};

use ares_license::{Decision, Permit};
use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry, include_image};
use tauri_plugin_notification::NotificationExt;

use crate::app::show_main_window;
use crate::apps::{self, App, AppId, Standing};
use crate::policy::Places;
use crate::skills::Library;
use crate::{account, alerts, commands, config, paths};
pub use news::has_notified;
use news::{News, Newsroom, Now};
use summary::{Action, Facts, Icon, License, Summary, off_text, off_title};
pub use traffic::Meter;

const TRAY: &str = "main";
const OPEN: &str = "Open Ares AI";
const QUIT: &str = "Quit";
/// The interface goes to Activity when it hears this.
const SHOW_ACTIVITY_EVENT: &str = "show-activity";
const SHOW_TRAFFIC_EVENT: &str = "show-traffic";
/// Finds what nothing tells Ares AI about, such as a date or a change in another app.
const TICK: Duration = Duration::from_secs(30);
/// Several changes at once lead to one update.
const PAUSE: Duration = Duration::from_millis(200);

static WAKE: OnceLock<Sender<()>> = OnceLock::new();
static IS_WANTED: AtomicBool = AtomicBool::new(false);

/// Updates the menu bar soon, because something may have changed.
pub fn refresh() {
    if let Some(wake) = WAKE.get() {
        let _ = wake.send(());
    }
}

/// The user has just changed protection, so that needs no notification.
pub fn refresh_after_change() {
    IS_WANTED.store(true, Ordering::Release);
    refresh();
}

/// Says nothing about protection until it is known.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("open", OPEN)
        .text("quit", QUIT)
        .build()?;
    TrayIconBuilder::with_id(TRAY)
        .icon_templated(image(Icon::Off))
        .tooltip("Ares AI")
        .menu(&menu)
        .on_menu_event(|app, event| on_click(app, event.id.as_ref()))
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Enter { .. } | TrayIconEvent::Click { .. } = event {
                traffic::watch(icon.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn spawn(app: AppHandle, places: Places) -> io::Result<()> {
    let exe = paths::program()?;
    let (wake, woken) = channel();
    let _ = WAKE.set(wake);
    let keeper = thread::Builder::new().name("menu-bar".to_owned());
    keeper.spawn(move || keep(&app, &places, &exe, &woken))?;
    Ok(())
}

fn keep(app: &AppHandle, places: &Places, exe: &Path, woken: &Receiver<()>) {
    let mut shown = None;
    let mut newsroom = Newsroom::new(&places.data);
    loop {
        let permit = ares_license::permit(&places.data);
        let facts = facts(app, places, exe, &permit);
        let summary = Summary::new(&facts);
        let news = newsroom.next(Now {
            is_protecting: summary.is_protecting,
            is_wanted: IS_WANTED.swap(false, Ordering::AcqRel),
            must_connect: facts.license.connect_by.is_some(),
            at: Instant::now(),
            time: ares_license::now(),
        });
        if let Some(news) = news {
            notify(app, news, &facts.license);
        }
        if shown.as_ref() != Some(&summary) && show(app, &summary).is_ok() {
            shown = Some(summary);
        }
        if woken.recv_timeout(TICK).is_ok() {
            thread::sleep(PAUSE);
            while woken.try_recv().is_ok() {}
        }
    }
}

fn facts(app: &AppHandle, places: &Places, exe: &Path, permit: &Permit) -> Facts {
    let tools = apps::list(places, exe).into_iter();
    let library = app.state::<Library>();
    let skills = library.list(places, permit).map(|listed| listed.skills);
    let skills = skills.unwrap_or_default();
    // With no room for history, only what needs the user is left.
    let alerts = alerts::list(&places.data, 0);
    let license = permit.license.as_ref();
    let waiting = license.filter(|_| permit.decision == Decision::NotStarted);
    Facts {
        license: License {
            decision: permit.decision,
            connect_by: permit.connect_before().and_then(day),
            starts_on: waiting.and_then(|license| day(license.starts_at)),
            offers: account::offers(app),
        },
        can_read_settings: config::load(&places.data).is_ok(),
        tools: tools
            .filter_map(|app| Some((app.name(), app.standing()?)))
            .collect(),
        alerts: alerts.map_or(0, |alerts| alerts.len()),
        skills: skills.iter().filter(|skill| skill.needs_look()).count(),
    }
}

/// The day on this Mac, such as "Dec 23, 2026". The standard library knows no time zones.
fn day(seconds: i64) -> Option<String> {
    let mut date = Command::new("/bin/date");
    date.args(["-r", &seconds.to_string(), "+%b %e, %Y"]);
    let output = date.env("LC_ALL", "C").output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let words: Vec<&str> = text.split_whitespace().collect();
    (words.len() == 3).then(|| words.join(" "))
}

fn show(app: &AppHandle, summary: &Summary) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY) else {
        return Ok(());
    };
    tray.set_menu(Some(menu(app, summary)?))?;
    tray.set_icon_templated(Some(image(summary.icon)))?;
    tray.set_tooltip(Some(format!("Ares AI: {}", summary.state)))
}

fn menu(app: &AppHandle, summary: &Summary) -> tauri::Result<Menu<Wry>> {
    let mut menu = MenuBuilder::new(app);
    for line in [&summary.state].into_iter().chain(&summary.hints) {
        let line = MenuItemBuilder::new(line).enabled(false).build(app)?;
        menu = menu.item(&line);
    }
    for action in &summary.actions {
        menu = menu.text(action.label(), action.label());
    }
    let title = MenuItemBuilder::new(traffic::TITLE).enabled(false);
    let menu = menu.separator().item(&title.build(app)?);
    let menu = menu.separator().text("open", OPEN).text("quit", QUIT);
    let menu = menu.build()?;
    // After the title, and before the last separator.
    let at = menu.items()?.len() - 3;
    app.state::<Meter>().place(app, &menu, at)?;
    Ok(menu)
}

fn on_click(app: &AppHandle, id: &str) {
    match id {
        "open" => show_main_window(app),
        "quit" => app.exit(0),
        traffic::LINE => {
            show_main_window(app);
            let _ = app.emit(SHOW_TRAFFIC_EVENT, ());
        }
        _ => {
            if let Some(action) = Action::from_label(id) {
                run(app, action);
            }
        }
    }
}

/// What can take a while happens on a thread. If it fails, the window shows why.
fn run(app: &AppHandle, action: Action) {
    let work: fn(&AppHandle) -> Result<(), String> = match action {
        Action::Review => {
            show_main_window(app);
            let _ = app.emit(SHOW_ACTIVITY_EVENT, ());
            return;
        }
        Action::Choose | Action::Plans => return show_main_window(app),
        Action::Repair => |_| repair(),
        Action::Connect | Action::Retry | Action::LoadLicense => |app| {
            let read = account::commands::refresh_license(app.state());
            account::emit(app);
            match read?.may_run() {
                true => Ok(()),
                false => Err("The license still does not let Ares AI run.".to_owned()),
            }
        },
        Action::Renew => |app| account::commands::open_renew_page(app.state()),
        Action::Support => |app| account::commands::open_support_page(app.state()),
    };
    let app = app.clone();
    let worker = thread::Builder::new().name("menu-action".to_owned());
    let _ = worker.spawn(move || {
        if work(&app).is_err() {
            show_main_window(&app);
        }
    });
}

/// Turns on again what the user has turned on before.
fn repair() -> Result<(), String> {
    let apps = commands::list_apps()?.into_iter();
    let broken = apps.filter(|app| app.standing() == Some(Standing::Repair));
    let ids: Vec<AppId> = broken.map(|app| app.id()).collect();
    let apps = commands::set_app_protection(ids.clone(), true)?;
    let is_working = |app: &App| !ids.contains(&app.id()) || !app.has_error();
    match apps.iter().all(is_working) {
        true => Ok(()),
        false => Err("Some tools could not be repaired.".to_owned()),
    }
}

/// Template images: macOS colours them for the menu bar. The solid A means that protection works,
/// the outline that it does not, and the dot that the user has to do something.
fn image(icon: Icon) -> Image<'static> {
    match icon {
        Icon::On => include_image!("icons/tray.png"),
        Icon::NeedsYou => include_image!("icons/tray-needs-you.png"),
        Icon::Off => include_image!("icons/tray-off.png"),
        Icon::NotProtected => include_image!("icons/tray-not-protected.png"),
    }
}

fn notify(app: &AppHandle, news: News, license: &License) {
    let (title, text) = match news {
        News::Stopped => (off_title(license), off_text(license.decision)),
        News::WorksAgain => (
            "Protection is on again".to_owned(),
            "Your AI tools are being checked.",
        ),
        News::MustConnect => {
            let day = license.connect_by.as_deref().unwrap_or_default();
            let text = "Ares AI needs to connect by then. Connect this Mac to the internet and \
                        keep Ares AI open.";
            (format!("Protection stops on {day}"), text)
        }
    };
    let notification = app.notification().builder();
    let _ = notification.title(title).body(text).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_day_like_the_window() {
        // Noon in UTC is the same day in most of the world, and never more than one day off.
        let text = day(1_798_027_200).unwrap();
        assert!(["Dec 23, 2026", "Dec 24, 2026"].contains(&text.as_str()));
    }

    #[test]
    fn the_icons_differ_in_shape() {
        let icons = [Icon::On, Icon::NeedsYou, Icon::Off, Icon::NotProtected];
        let icons = icons.map(image);
        let shape = |icon: &Image<'_>| -> Vec<bool> {
            let pixels = icon.rgba().chunks(4);
            pixels.map(|pixel| pixel[3] > 127).collect()
        };
        for (index, icon) in icons.iter().enumerate() {
            assert_eq!((icon.width(), icon.height()), (44, 44));
            let is_black = |pixel: &[u8]| pixel[..3] == [0, 0, 0] || pixel[3] == 0;
            assert!(icon.rgba().chunks(4).all(is_black));
            for other in &icons[index + 1..] {
                let pairs = shape(icon).into_iter().zip(shape(other));
                assert!(pairs.filter(|(a, b)| a != b).count() > 100);
            }
        }
    }
}
