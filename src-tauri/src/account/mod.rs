//! The account, the license and start at login, for the interface.

pub mod commands;
pub mod startup;
mod system;
mod view;

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use std::{io, thread};

use ares_account::{Account, BrowserSignIn, Client, Failure, Keychain, Phase, Session, SignIn};
use ares_license::{Decision, link_host, now, service_key, service_url};
use tauri::{AppHandle, Emitter, Manager, Url};

use crate::{menu_bar, skills, update};

const CHANGED_EVENT: &str = "account-changed";
/// How often the dates of the license are compared with the clock.
const TICK: Duration = Duration::from_secs(30);

/// Stays empty in a test build without the service.
#[derive(Default)]
pub struct Accounts {
    service: OnceLock<Service>,
}

pub struct Service {
    account: Arc<Account<Keychain>>,
    /// Ends the pause of the keeper.
    wake: Mutex<Sender<()>>,
    problem: Arc<Mutex<Option<&'static str>>>,
}

impl Service {
    fn wake(&self) {
        let wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = wake.send(());
    }

    fn set_problem(&self, failure: Option<&Failure>) {
        set(&self.problem, failure);
    }
}

fn set(problem: &Mutex<Option<&'static str>>, failure: Option<&Failure>) {
    let name = failure.and_then(view::problem);
    *problem.lock().unwrap_or_else(PoisonError::into_inner) = name;
}

/// The page of the service where the user signs in for this Mac.
fn sign_in_page(host: &str) -> Option<Url> {
    Url::parse(&format!("https://{host}/connect")).ok()
}

fn sign_in(url: &str, host: &str) -> Option<Box<dyn SignIn>> {
    let page = sign_in_page(host)?;
    let client = Client::new(url);
    Some(Box::new(BrowserSignIn::new(client, page, system::open)))
}

/// Keeps the license fresh from now on, unless this build has no service.
pub fn start(app: &AppHandle, dir: Option<&Path>) -> io::Result<()> {
    let (Some(url), Some(key), Some(dir)) = (service_url(), service_key(), dir) else {
        return Ok(());
    };
    let session = Session::new(Client::new(url), Keychain::default(), dir, key);
    let data = dir.to_owned();
    let session = session.with_approvals(move || skills::to_share(&data));
    let updater = app.clone();
    let session = session.with_updates(move |offered| update::start(&updater, offered));
    let account = Arc::new(Account::new(
        session,
        link_host().and_then(|host| sign_in(url, host)),
        system::mac,
    ));
    let (wake, woken) = channel();
    let problem = Arc::default();
    keep(app.clone(), &account, &problem, woken)?;
    watch_dates(app.clone(), &account)?;
    let service = Service {
        account,
        wake: Mutex::new(wake),
        problem,
    };
    let _ = app.state::<Accounts>().service.set(service);
    emit(app);
    Ok(())
}

fn keep(
    app: AppHandle,
    account: &Arc<Account<Keychain>>,
    problem: &Arc<Mutex<Option<&'static str>>>,
    woken: Receiver<()>,
) -> io::Result<()> {
    let (account, problem) = (Arc::clone(account), Arc::clone(problem));
    let keeper = thread::Builder::new().name("license-keeper".to_owned());
    keeper.spawn(move || {
        let report = |failure: Option<&Failure>| set(&problem, failure);
        ares_account::run(account.session(), &woken, &|| emit(&app), &report);
    })?;
    Ok(())
}

/// A license can end while nothing else happens. The interface has to hear about it.
fn watch_dates(app: AppHandle, account: &Arc<Account<Keychain>>) -> io::Result<()> {
    let account = Arc::clone(account);
    let watcher = thread::Builder::new().name("license-dates".to_owned());
    watcher.spawn(move || {
        let mut last = standing(&account);
        loop {
            thread::sleep(TICK);
            let next = standing(&account);
            if next != last {
                last = next;
                emit(&app);
            }
        }
    })?;
    Ok(())
}

fn standing(account: &Account<Keychain>) -> (Decision, Option<i64>) {
    let permit = account.session().permit_at(now());
    (permit.decision, permit.connect_before())
}

/// The account, unless this build has no service.
pub fn current(app: &AppHandle) -> Option<Arc<Account<Keychain>>> {
    let accounts = app.state::<Accounts>();
    accounts
        .service
        .get()
        .map(|service| Arc::clone(&service.account))
}

/// Sends new approvals of skills soon, or takes them back, as the user has chosen. After a
/// failure, the keeper tries again with the next connection.
pub fn share_approvals(app: &AppHandle) {
    let accounts = app.state::<Accounts>();
    let Some(service) = accounts.service.get() else {
        return;
    };
    let (app, account) = (app.clone(), Arc::clone(&service.account));
    let sharing = thread::Builder::new().name("skill-approvals".to_owned());
    let _ = sharing.spawn(move || {
        if account.session().share_approvals().is_ok() {
            emit(&app);
        }
    });
}

/// What the menu bar can offer when the license stops protection.
#[derive(Debug, Default, Clone, Copy)]
pub struct Offers {
    pub can_renew: bool,
    pub can_get_support: bool,
    pub can_sign_in: bool,
    pub is_signed_in: bool,
}

pub fn offers(app: &AppHandle) -> Offers {
    let accounts = app.state::<Accounts>();
    let (Some(service), Some(host)) = (accounts.service.get(), link_host()) else {
        return Offers::default();
    };
    let settings = service.account.session().settings();
    Offers {
        can_renew: settings.renew_address(host).is_some(),
        can_get_support: settings.support_address(host).is_some(),
        can_sign_in: service.account.can_sign_in(),
        is_signed_in: service.account.phase() == Phase::SignedIn,
    }
}

pub fn emit(app: &AppHandle) {
    let _ = app.emit(CHANGED_EVENT, ());
    menu_bar::refresh();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_in_on_the_page_of_the_service() {
        let sign_in = sign_in("https://ares.example/api", "ares.example");
        assert!(sign_in.is_some());
        let page = sign_in_page("ares.example").unwrap();
        assert_eq!(page.as_str(), "https://ares.example/connect");
    }
}
