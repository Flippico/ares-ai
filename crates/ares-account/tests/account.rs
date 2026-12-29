mod common;

use ares_account::{
    Account, Failure, KeyOutcome, OtherMac, Phase, SignIn, SignOutOutcome, UserToken,
};
use common::{Memory, Service, mac, session, user};
use tempfile::{TempDir, tempdir};

/// A user who signs in at once.
struct AtOnce;

impl SignIn for AtOnce {
    fn token(&self, _: &dyn Fn() -> bool) -> Result<UserToken, Failure> {
        Ok(user())
    }
}

/// A user who never comes back from the browser.
struct Never;

impl SignIn for Never {
    fn token(&self, is_cancelled: &dyn Fn() -> bool) -> Result<UserToken, Failure> {
        while !is_cancelled() {
            std::thread::yield_now();
        }
        Ok(user())
    }
}

fn account(service: &Service, sign_in: Option<Box<dyn SignIn>>) -> (Account<Memory>, TempDir) {
    let dir = tempdir().unwrap();
    let (session, _) = session(service, dir.path());
    (Account::new(session, sign_in, mac), dir)
}

fn sign_in(account: &Account<Memory>) {
    let number = account.start().unwrap();
    assert_eq!(account.phase(), Phase::SigningIn);
    account.finish(number).unwrap();
}

#[test]
fn a_version_without_sign_in_says_so() {
    let service = Service::start();
    let (account, _dir) = account(&service, None);
    assert!(!account.can_sign_in());
    assert!(matches!(account.start(), Err(Failure::NoSignIn)));
    assert_eq!(account.phase(), Phase::SignedOut);
    let outcome = account.enter_key("ARES-GOOD", false).unwrap();
    assert_eq!(outcome, KeyOutcome::SignInNeeded);
    assert!(service.requests().is_empty());
}

#[test]
fn signs_in_and_enters_a_key_later() {
    let service = Service::start();
    let (account, _dir) = account(&service, Some(Box::new(AtOnce)));
    sign_in(&account);
    assert_eq!(account.phase(), Phase::SignedIn);
    let enter = |key, replace| account.enter_key(key, replace).unwrap();
    assert_eq!(enter("ARES-BAD", true), KeyOutcome::Refused);
    assert_eq!(enter("ARES-GOOD", false), KeyOutcome::ReplaceNeeded);
    assert_eq!(enter("ARES-GOOD", true), KeyOutcome::Accepted);
    let claims = "POST /v1/device/license/claim";
    let asked = service.requests();
    assert_eq!(asked.iter().filter(|line| *line == claims).count(), 3);
    assert_eq!(account.sign_out(false).unwrap(), SignOutOutcome::SignedOut);
    assert_eq!(account.phase(), Phase::SignedOut);
}

#[test]
fn asks_for_a_key_during_the_sign_in() {
    let service = Service::start();
    service.change(|answers| answers.needs_key = true);
    let (account, _dir) = account(&service, Some(Box::new(AtOnce)));
    sign_in(&account);
    assert_eq!(account.phase(), Phase::KeyNeeded);
    let outcome = account.enter_key("ARES-BAD", false).unwrap();
    assert_eq!(outcome, KeyOutcome::Refused);
    assert_eq!(account.phase(), Phase::KeyNeeded, "the user can try again");
    let outcome = account.enter_key("ARES-GOOD", false).unwrap();
    assert_eq!(outcome, KeyOutcome::Accepted);
    assert_eq!(account.phase(), Phase::SignedIn);
}

#[test]
fn makes_room_by_removing_another_mac() {
    let service = Service::start();
    service.change(|answers| answers.macs = vec!["Old Mac".into(), "Desk".into()]);
    let (account, _dir) = account(&service, Some(Box::new(AtOnce)));
    sign_in(&account);
    let macs = ["Old Mac", "Desk"].map(|name| OtherMac {
        name: name.into(),
        last_contact: Some(1_798_192_800),
    });
    assert_eq!(account.phase(), Phase::TooManyMacs(macs.to_vec()));
    service.change(|answers| answers.is_down = true);
    assert!(account.remove_mac(0).is_err());
    assert_eq!(account.phase(), Phase::TooManyMacs(macs.to_vec()));
    service.change(|answers| answers.is_down = false);
    account.remove_mac(9).unwrap();
    assert!(matches!(account.phase(), Phase::TooManyMacs(_)));
    account.remove_mac(0).unwrap();
    assert_eq!(account.phase(), Phase::SignedIn);
    service.change(|answers| assert_eq!(answers.macs, ["Desk"]));
    assert!(matches!(account.remove_mac(0), Err(Failure::SignedOut)));
}

#[test]
fn a_cancelled_sign_in_changes_nothing_later() {
    let service = Service::start();
    let (account, _dir) = account(&service, Some(Box::new(Never)));
    let number = account.start().unwrap();
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| account.finish(number));
        account.cancel();
        assert_eq!(account.phase(), Phase::SignedOut);
        assert!(matches!(waiting.join().unwrap(), Err(Failure::Cancelled)));
    });
    assert!(service.requests().is_empty(), "the late token is not used");
}

#[test]
fn says_when_this_mac_still_counts() {
    let service = Service::start();
    let (account, _dir) = account(&service, Some(Box::new(AtOnce)));
    sign_in(&account);
    service.change(|answers| answers.is_down = true);
    assert_eq!(account.sign_out(false).unwrap(), SignOutOutcome::NotReached);
    assert_eq!(account.phase(), Phase::SignedIn);
    assert_eq!(account.sign_out(true).unwrap(), SignOutOutcome::OnlyHere);
    assert_eq!(account.phase(), Phase::SignedOut);
}

#[test]
fn sends_the_model_until_the_user_chooses_a_name() {
    let service = Service::start();
    let (account, _dir) = account(&service, Some(Box::new(AtOnce)));
    sign_in(&account);
    service.change(|answers| assert_eq!(answers.name, "Test Mac"));
    account.rename_mac("  Studio ").unwrap();
    assert_eq!(account.mac_name(), "Studio");
    service.change(|answers| assert_eq!(answers.name, "Studio"));
    for bad in ["", "  ", "<b>", "a\nb", &"x".repeat(81)] {
        assert!(matches!(account.rename_mac(bad), Err(Failure::BadName)));
    }
    service.change(|answers| answers.is_down = true);
    assert!(account.rename_mac("Desk").is_err());
    assert_eq!(
        account.mac_name(),
        "Studio",
        "both sides keep the same name"
    );
    account.sign_out(true).unwrap();
    assert_eq!(account.mac_name(), "Test Mac");
    account.rename_mac("Desk").unwrap();
    service.change(|answers| answers.is_down = false);
    sign_in(&account);
    service.change(|answers| assert_eq!(answers.name, "Desk"));
}
