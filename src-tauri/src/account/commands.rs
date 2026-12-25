use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

use ares_account::{Failure, KeyOutcome, SignOutOutcome};
use ares_license::link_host;
use tauri::{AppHandle, Manager, State, Url};

use super::view::{AccountView, KeyResult, SignOutResult, view};
use super::{Accounts, Service, emit};
use crate::menu_bar;

const NO_SERVICE: &str = "This version of Ares AI has no license service.";

fn service<'a>(accounts: &'a State<'_, Accounts>) -> Result<&'a Service, String> {
    accounts.service.get().ok_or_else(|| NO_SERVICE.to_owned())
}

fn text(failure: Failure) -> String {
    failure.to_string()
}

#[tauri::command(async)]
pub fn get_account(accounts: State<'_, Accounts>) -> Result<AccountView, String> {
    Ok(view(accounts.service.get()))
}

/// Returns at once. The rest happens on a thread, and `account-changed` tells when it is done.
#[tauri::command(async)]
pub fn start_sign_in(app: AppHandle, accounts: State<'_, Accounts>) -> Result<AccountView, String> {
    let number = service(&accounts)?.account.start().map_err(text)?;
    let waiting = thread::Builder::new().name("sign-in".to_owned());
    let started = waiting.spawn(move || {
        let accounts = app.state::<Accounts>();
        if let Some(service) = accounts.service.get() {
            let result = service.account.finish(number);
            service.set_problem(result.as_ref().err());
            service.wake();
        }
        emit(&app);
    });
    started.map_err(|e| format!("Ares AI could not start the sign-in: {e}"))?;
    get_account(accounts)
}

#[tauri::command(async)]
pub fn cancel_sign_in(accounts: State<'_, Accounts>) -> Result<AccountView, String> {
    service(&accounts)?.account.cancel();
    get_account(accounts)
}

#[tauri::command(async)]
pub fn enter_license_key(
    accounts: State<'_, Accounts>,
    key: String,
    replace: bool,
) -> Result<KeyResult, String> {
    let service = service(&accounts)?;
    let key = key.trim();
    let outcome = service.account.enter_key(key, replace).map_err(text)?;
    Ok(match outcome {
        KeyOutcome::Accepted => {
            read_again(service);
            KeyResult::Accepted {
                account: Box::new(view(Some(service))),
            }
        }
        KeyOutcome::ReplaceNeeded => KeyResult::ReplaceNeeded,
        KeyOutcome::Refused => KeyResult::Refused,
        KeyOutcome::TooMany => KeyResult::TooMany,
        KeyOutcome::SignInNeeded => KeyResult::SignInNeeded,
    })
}

#[tauri::command(async)]
pub fn refresh_license(accounts: State<'_, Accounts>) -> Result<AccountView, String> {
    read_again(service(&accounts)?);
    get_account(accounts)
}

#[tauri::command(async)]
pub fn remove_mac(accounts: State<'_, Accounts>, number: usize) -> Result<AccountView, String> {
    let service = service(&accounts)?;
    service.account.remove_mac(number).map_err(text)?;
    read_again(service);
    get_account(accounts)
}

/// Without this, the service knows this Mac only by its model.
#[tauri::command(async)]
pub fn set_device_name(accounts: State<'_, Accounts>, name: String) -> Result<AccountView, String> {
    service(&accounts)?
        .account
        .rename_mac(&name)
        .map_err(text)?;
    get_account(accounts)
}

#[tauri::command(async)]
pub fn sign_out(
    accounts: State<'_, Accounts>,
    even_offline: bool,
) -> Result<SignOutResult, String> {
    let service = service(&accounts)?;
    let outcome = service.account.sign_out(even_offline).map_err(text)?;
    if outcome != SignOutOutcome::NotReached {
        service.set_problem(None);
        service.wake();
        menu_bar::refresh_after_change();
    }
    let account = Box::new(view(Some(service)));
    Ok(match outcome {
        SignOutOutcome::SignedOut => SignOutResult::SignedOut { account },
        SignOutOutcome::OnlyHere => SignOutResult::SignedOutHere { account },
        SignOutOutcome::NotReached => SignOutResult::NotReached,
    })
}

/// The full key never goes to the interface.
#[tauri::command(async)]
pub fn copy_license_key(accounts: State<'_, Accounts>) -> Result<(), String> {
    let license = service(&accounts)?.account.session().permit().license;
    let license = license.ok_or("There is no license on this Mac.")?;
    copy(license.key.expose()).map_err(|e| format!("Ares AI could not copy the key: {e}"))
}

#[tauri::command(async)]
pub fn open_renew_page(accounts: State<'_, Accounts>) -> Result<(), String> {
    let settings = service(&accounts)?.account.session().settings();
    let address = link_host().and_then(|host| settings.renew_address(host));
    open(address)
}

/// Opens a page, or a new message in the mail app.
#[tauri::command(async)]
pub fn open_support_page(accounts: State<'_, Accounts>) -> Result<(), String> {
    let settings = service(&accounts)?.account.session().settings();
    open(link_host().and_then(|host| settings.support_address(host)))
}

/// Only for addresses that `AppSettings` has checked.
fn open(address: Option<Url>) -> Result<(), String> {
    let address = address.ok_or("There is no page to open.")?;
    let opened = Command::new("/usr/bin/open").arg(address.as_str()).status();
    match opened {
        Ok(status) if status.success() => Ok(()),
        _ => Err(format!("Ares AI could not open {address}.")),
    }
}

/// A failure shows as `refreshProblem`. The keeper tries again later.
fn read_again(service: &Service) {
    let result = service.account.session().refresh();
    service.set_problem(result.as_ref().err());
    service.wake();
}

fn copy(text: &str) -> std::io::Result<()> {
    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .spawn()?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(text.as_bytes())?;
    }
    match child.wait()?.success() {
        true => Ok(()),
        false => Err(std::io::Error::other("pbcopy failed")),
    }
}
