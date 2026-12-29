//! The part of the menu that says how much goes to the AI providers right now. It is measured only
//! while the user is at the icon or in the menu.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Manager, Wry};

use crate::paths;
use crate::traffic::{Now, Rate, Traffic, Viewer};

/// The ID of each line. All of them open the page with the traffic.
pub const LINE: &str = "traffic";
pub const TITLE: &str = "Traffic to AI providers";
const MEASURING: &str = "Measuring…";
/// Nothing tells Ares AI that the menu has closed.
const LONGEST: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(1);
/// The first number should be there soon after the menu opens.
const FIRST: Duration = Duration::from_millis(300);
/// Below this, a connection only says that it is still there. The window has the same limit.
const QUIET: u64 = 300;
const KB: f64 = 1024.0;

#[derive(Default)]
pub struct Meter {
    section: Mutex<Section>,
    /// When to stop measuring. `None` while nothing is measured.
    until: Mutex<Option<Instant>>,
}

#[derive(Default)]
struct Section {
    place: Option<(Menu<Wry>, usize)>,
    items: Vec<MenuItem<Wry>>,
}

impl Meter {
    /// Puts the lines into a new menu, before the item at this position.
    pub fn place(&self, app: &AppHandle, menu: &Menu<Wry>, at: usize) -> tauri::Result<()> {
        let mut section = lock(&self.section);
        let texts = section.items.iter().map(MenuItem::text);
        let mut texts = texts.collect::<tauri::Result<Vec<String>>>()?;
        if texts.is_empty() {
            texts.push(MEASURING.to_owned());
        }
        *section = Section {
            place: Some((menu.clone(), at)),
            items: Vec::new(),
        };
        section.say(app, &texts)
    }

    fn say(&self, app: &AppHandle, texts: &[String]) {
        // Without a menu, there is nothing to update. The next look tries again.
        let _ = lock(&self.section).say(app, texts);
    }

    fn is_done(&self) -> bool {
        let mut until = lock(&self.until);
        if until.is_some_and(|until| Instant::now() < until) {
            return false;
        }
        *until = None;
        true
    }
}

impl Section {
    /// Changes the lines in place, so that an open menu shows it.
    fn say(&mut self, app: &AppHandle, texts: &[String]) -> tauri::Result<()> {
        let Some((menu, at)) = &self.place else {
            return Ok(());
        };
        for (index, text) in texts.iter().enumerate() {
            if let Some(item) = self.items.get(index) {
                item.set_text(text)?;
                continue;
            }
            let item = MenuItem::with_id(app, LINE, text, true, None::<&str>)?;
            menu.insert(&item, at + index)?;
            self.items.push(item);
        }
        while self.items.len() > texts.len() {
            if let Some(item) = self.items.pop() {
                menu.remove(&item)?;
            }
        }
        Ok(())
    }
}

/// Measures for a while, because the user is at the icon.
pub fn watch(app: &AppHandle) {
    let meter = app.state::<Meter>();
    if lock(&meter.until)
        .replace(Instant::now() + LONGEST)
        .is_some()
    {
        return;
    }
    let app = app.clone();
    let worker = thread::Builder::new().name("menu-traffic".to_owned());
    if worker.spawn(move || measure(&app)).is_err() {
        *lock(&meter.until) = None;
    }
}

fn measure(app: &AppHandle) {
    let meter = app.state::<Meter>();
    let traffic = app.state::<Traffic>();
    let mut pause = FIRST;
    while !meter.is_done() {
        let now = paths::claude_dir().map(|claude| traffic.now(Viewer::Menu, &claude));
        match now {
            Some(Ok(now)) => meter.say(app, &lines(&now)),
            _ => meter.say(app, &["Can’t measure the traffic".to_owned()]),
        }
        thread::sleep(pause);
        pause = EVERY;
    }
    // Old numbers would look like new ones the next time.
    meter.say(app, &[MEASURING.to_owned()]);
}

fn lines(now: &Now) -> Vec<String> {
    let Some(rates) = now.rates() else {
        return vec![MEASURING.to_owned()];
    };
    if rates.is_empty() {
        return vec!["No connection to an AI provider".to_owned()];
    }
    rates.iter().map(|(name, rate)| line(name, rate)).collect()
}

fn line(provider: &str, rate: &Rate) -> String {
    if rate.sent + rate.received < QUIET {
        return format!("{provider}: connected, quiet right now");
    }
    let (sent, received) = (speed(rate.sent), speed(rate.received));
    format!("{provider}: ↑ {sent}  ↓ {received}")
}

/// Written as in the window.
fn speed(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let kb = bytes as f64 / KB;
    match bytes {
        0..50 => "0 KB/s".to_owned(),
        50..1_024 => format!("{kb:.1} KB/s"),
        1_024..1_048_576 => format!("{kb:.0} KB/s"),
        _ => format!("{:.1} MB/s", kb / KB),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_much_goes_to_a_provider() {
        let say = |sent, received| line("Anthropic", &Rate { sent, received });
        assert_eq!(say(15_300, 512), "Anthropic: ↑ 15 KB/s  ↓ 0.5 KB/s");
        assert_eq!(say(0, 2_621_440), "Anthropic: ↑ 0 KB/s  ↓ 2.5 MB/s");
        assert_eq!(say(100, 100), "Anthropic: connected, quiet right now");
    }
}
