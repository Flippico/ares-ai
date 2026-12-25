//! The icon in the menu bar, its menu, and the notification when protection stops.

mod stopped;
mod summary;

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
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, include_image};
use tauri_plugin_notification::NotificationExt;

use crate::app::show_main_window;
use crate::policy::Places;
use crate::skills::Library;
use crate::{alerts, apps, config, notice};
use stopped::Stopped;
pub use stopped::has_notified;
use summary::{Facts, Icon, Summary};

const TRAY: &str = "main";
/// The interface goes to Activity when it hears this.
const SHOW_ACTIVITY_EVENT: &str = "show-activity";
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

/// The user has just turned protection off, so that needs no notification.
pub fn refresh_after_off() {
    IS_WANTED.store(true, Ordering::Release);
    refresh();
}

/// Says nothing about protection until it is known.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("open", "Open")
        .text("quit", "Quit")
        .build()?;
    TrayIconBuilder::with_id(TRAY)
        .icon_templated(image(Icon::Off))
        .tooltip("Ares AI")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "activity" => {
                show_main_window(app);
                let _ = app.emit(SHOW_ACTIVITY_EVENT, ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub fn spawn(app: AppHandle, places: Places) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let (wake, woken) = channel();
    let _ = WAKE.set(wake);
    let keeper = thread::Builder::new().name("menu-bar".to_owned());
    keeper.spawn(move || keep(&app, &places, &exe, &woken))?;
    Ok(())
}

fn keep(app: &AppHandle, places: &Places, exe: &Path, woken: &Receiver<()>) {
    let mut shown = None;
    let mut stopped = Stopped::new(&places.data);
    loop {
        let permit = ares_license::permit(&places.data);
        let summary = Summary::new(&facts(app, places, exe, &permit));
        let is_wanted = IS_WANTED.swap(false, Ordering::AcqRel);
        if stopped.is_news(summary.is_protecting, is_wanted, Instant::now()) {
            notify(app, permit.decision);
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
    let tools = apps::list(places, exe);
    let library = app.state::<Library>();
    let skills = library.list(places, permit).map(|listed| listed.skills);
    let skills = skills.unwrap_or_default();
    // With no room for history, only what needs the user is left.
    let alerts = alerts::list(&places.data, 0);
    Facts {
        decision: permit.decision,
        connect_by: permit.connect_before().and_then(day),
        can_read_settings: config::load(&places.data).is_ok(),
        tools: tools.iter().filter_map(apps::App::standing).collect(),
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
    let needs = summary.needs.iter().map(String::as_str);
    let texts = ["Ares AI", &summary.state].into_iter().chain(needs);
    tray.set_tooltip(Some(texts.collect::<Vec<_>>().join(", ")))
}

/// The most important line comes first: what needs the user, unless protection is off.
fn menu(app: &AppHandle, summary: &Summary) -> tauri::Result<Menu<tauri::Wry>> {
    let text = |text: &str| MenuItemBuilder::new(text).enabled(false).build(app);
    let state = text(&summary.state)?;
    let needs = summary.needs.as_ref().map(|needs| {
        let item = MenuItemBuilder::with_id("activity", needs);
        item.build(app)
    });
    let needs = needs.transpose()?;
    let mut menu = MenuBuilder::new(app);
    let is_off = summary.icon == Icon::Off;
    if is_off {
        menu = menu.item(&state);
    }
    if let Some(needs) = &needs {
        menu = menu.item(needs);
    }
    if !is_off {
        menu = menu.item(&state);
    }
    if let Some(connect) = &summary.connect {
        menu = menu.item(&text(connect)?);
    }
    let menu = menu.separator().text("open", "Open").text("quit", "Quit");
    menu.build()
}

/// Template images: macOS colours them for the menu bar. They differ in shape, not in colour.
fn image(icon: Icon) -> Image<'static> {
    match icon {
        Icon::On => include_image!("icons/tray.png"),
        Icon::NeedsYou => include_image!("icons/tray-needs-you.png"),
        Icon::Off => include_image!("icons/tray-off.png"),
    }
}

fn notify(app: &AppHandle, decision: Decision) {
    let body = match decision.is_allowed() {
        true => "Your AI tools work without checks. Open Ares AI to see why.".to_owned(),
        false => notice::off(decision),
    };
    let notification = app.notification().builder();
    let _ = notification.title("Protection is off").body(body).show();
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
        let icons = [Icon::On, Icon::NeedsYou, Icon::Off].map(image);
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
