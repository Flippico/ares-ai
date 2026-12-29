use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ares_license::seconds;

use crate::client::Mac;
use crate::{Failure, KeyStore, MacInfo, Session, UserToken};

/// The token is dropped when the user takes longer than this.
const LONGEST_SIGN_IN: Duration = Duration::from_secs(10 * 60);
const LONGEST_NAME: usize = 80;

/// Gets the user's token. A sign-in in the browser will be one of these, once the service supports
/// it for apps: a return address on this Mac, `state`, PKCE and a code that works once.
pub trait SignIn: Send + Sync {
    /// Waits for the user. `is_cancelled` turns true when nobody wants the answer any more.
    fn token(&self, is_cancelled: &dyn Fn() -> bool) -> Result<UserToken, Failure>;
}

/// Another Mac of the user. Two can have the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherMac {
    pub name: String,
    /// Seconds since 1970.
    pub last_contact: Option<i64>,
}

impl From<&Mac> for OtherMac {
    fn from(mac: &Mac) -> Self {
        Self {
            name: mac.name.clone(),
            last_contact: mac.last_seen_at.as_deref().and_then(seconds),
        }
    }
}

/// What the interface shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    SignedOut,
    SigningIn,
    KeyNeeded,
    /// The license has no place for this Mac. The others, in the order that `remove_mac` counts.
    TooManyMacs(Vec<OtherMac>),
    SignedIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyOutcome {
    Accepted,
    /// The user has to agree that the key replaces the current license.
    ReplaceNeeded,
    Refused,
    TooMany,
    SignInNeeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignOutOutcome {
    SignedOut,
    /// Signed out only on this Mac. It still counts for the license.
    OnlyHere,
    NotReached,
}

enum Step {
    None,
    Waiting,
    KeyNeeded(UserToken),
    TooManyMacs(UserToken, Vec<Mac>),
}

struct Current {
    /// Rises with each sign-in and each cancelling, so that a late answer changes nothing.
    number: u64,
    step: Step,
    since: Instant,
}

/// The sign-in from the first click to a Mac with a license.
pub struct Account<K> {
    session: Session<K>,
    sign_in: Option<Box<dyn SignIn>>,
    /// Asked only when it is needed, because macOS takes a moment to answer.
    mac: LazyLock<MacInfo>,
    current: Mutex<Current>,
}

impl<K: KeyStore> Account<K> {
    /// Without `sign_in`, this version can't sign anyone in. `mac` names the model, not the
    /// computer, because the name of a computer often holds the name of a person.
    pub fn new(
        session: Session<K>,
        sign_in: Option<Box<dyn SignIn>>,
        mac: fn() -> MacInfo,
    ) -> Self {
        let current = Current {
            number: 0,
            step: Step::None,
            since: Instant::now(),
        };
        Self {
            session,
            sign_in,
            mac: LazyLock::new(mac),
            current: Mutex::new(current),
        }
    }

    pub fn session(&self) -> &Session<K> {
        &self.session
    }

    /// The name that the user chose, else the model.
    pub fn mac_name(&self) -> String {
        self.mac().name
    }

    pub fn rename_mac(&self, name: &str) -> Result<(), Failure> {
        let name = name.trim();
        let is_plain = !name.contains(|c: char| c.is_control() || matches!(c, '<' | '>'));
        if !is_plain || !(1..=LONGEST_NAME).contains(&name.chars().count()) {
            return Err(Failure::BadName);
        }
        let name = name.to_owned();
        self.session.rename(&MacInfo { name, ..self.mac() })
    }

    fn mac(&self) -> MacInfo {
        let mac = LazyLock::force(&self.mac).clone();
        match self.session.name() {
            Some(name) => MacInfo { name, ..mac },
            None => mac,
        }
    }

    pub fn can_sign_in(&self) -> bool {
        self.sign_in.is_some()
    }

    pub fn phase(&self) -> Phase {
        match &self.lock().step {
            Step::Waiting => Phase::SigningIn,
            Step::KeyNeeded(_) => Phase::KeyNeeded,
            Step::TooManyMacs(_, macs) => {
                Phase::TooManyMacs(macs.iter().map(OtherMac::from).collect())
            }
            Step::None if self.session.is_signed_in() => Phase::SignedIn,
            Step::None => Phase::SignedOut,
        }
    }

    /// Shows that a sign-in runs. Give the number to `finish` on a thread of its own.
    pub fn start(&self) -> Result<u64, Failure> {
        if !self.can_sign_in() {
            return Err(Failure::NoSignIn);
        }
        let mut current = self.lock();
        current.number += 1;
        current.step = Step::Waiting;
        current.since = Instant::now();
        Ok(current.number)
    }

    /// Waits for the user, then adds this Mac to their license.
    pub fn finish(&self, number: u64) -> Result<(), Failure> {
        let Some(sign_in) = &self.sign_in else {
            return Err(Failure::NoSignIn);
        };
        match sign_in.token(&|| self.lock().number != number) {
            Ok(_) if self.lock().number != number => Err(Failure::Cancelled),
            Ok(user) => self.register(number, user),
            Err(failure) => {
                self.set(number, Step::None);
                Err(failure)
            }
        }
    }

    pub fn cancel(&self) {
        let mut current = self.lock();
        current.number += 1;
        current.step = Step::None;
    }

    /// Works during a sign-in that needs a key, and on a Mac that is signed in.
    pub fn enter_key(&self, key: &str, replace: bool) -> Result<KeyOutcome, Failure> {
        let (number, step) = self.take();
        let claimed = match &step {
            Step::KeyNeeded(user) => self.session.claim(user, key, replace),
            Step::None if self.session.is_signed_in() => self.session.claim_here(key, replace),
            _ => Err(Failure::SignedOut),
        };
        match (claimed, step) {
            (Ok(()), Step::KeyNeeded(user)) => {
                self.register(number, user)?;
                Ok(KeyOutcome::Accepted)
            }
            (Ok(()), _) => Ok(KeyOutcome::Accepted),
            (Err(failure), step) => {
                self.set(number, step);
                outcome(failure)
            }
        }
    }

    /// Removes one of the Macs in `Phase::TooManyMacs`, then tries to add this one again.
    pub fn remove_mac(&self, number: usize) -> Result<(), Failure> {
        let (sign_in, step) = self.take();
        let Step::TooManyMacs(user, macs) = step else {
            self.set(sign_in, step);
            return Err(Failure::SignedOut);
        };
        let removed = match macs.get(number) {
            Some(mac) => self.session.remove_mac(&user, mac),
            None => Ok(()),
        };
        match removed {
            Ok(()) => self.register(sign_in, user),
            Err(failure) => {
                self.set(sign_in, Step::TooManyMacs(user, macs));
                Err(failure)
            }
        }
    }

    pub fn sign_out(&self, even_offline: bool) -> Result<SignOutOutcome, Failure> {
        self.cancel();
        match self.session.sign_out(false) {
            Ok(()) => Ok(SignOutOutcome::SignedOut),
            Err(_) if even_offline => {
                self.session.sign_out(true)?;
                Ok(SignOutOutcome::OnlyHere)
            }
            Err(Failure::Offline | Failure::Refused { .. } | Failure::Unreadable) => {
                Ok(SignOutOutcome::NotReached)
            }
            Err(failure) => Err(failure),
        }
    }

    /// The license itself is read by the keeper, so a failure there can't undo the sign-in.
    fn register(&self, number: u64, user: UserToken) -> Result<(), Failure> {
        let failure = match self.session.register(&user, &self.mac()) {
            Ok(()) => {
                self.set(number, Step::None);
                return Ok(());
            }
            Err(failure) => failure,
        };
        if failure.needs_key() {
            self.set(number, Step::KeyNeeded(user));
            return Ok(());
        }
        let macs = match failure.needs_room() {
            true => self.session.macs(&user),
            false => Err(failure),
        };
        match macs {
            Ok(macs) => {
                self.set(number, Step::TooManyMacs(user, macs));
                Ok(())
            }
            Err(failure) => {
                self.set(number, Step::None);
                Err(failure)
            }
        }
    }

    /// Takes the token out while the service is asked. Meanwhile, a sign-in shows as running.
    fn take(&self) -> (u64, Step) {
        let mut current = self.lock();
        let during = match current.step {
            Step::None => Step::None,
            _ => Step::Waiting,
        };
        let step = std::mem::replace(&mut current.step, during);
        (current.number, step)
    }

    fn set(&self, number: u64, step: Step) {
        let mut current = self.lock();
        if current.number == number {
            current.step = step;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Current> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let holds_token = matches!(current.step, Step::KeyNeeded(_) | Step::TooManyMacs(..));
        if holds_token && current.since.elapsed() > LONGEST_SIGN_IN {
            current.number += 1;
            current.step = Step::None;
        }
        current
    }
}

fn outcome(failure: Failure) -> Result<KeyOutcome, Failure> {
    match failure {
        Failure::SignedOut => Ok(KeyOutcome::SignInNeeded),
        failure if failure.is(409, "conflict") => Ok(KeyOutcome::ReplaceNeeded),
        failure if failure.is(422, "invalid_code") => Ok(KeyOutcome::Refused),
        failure if failure.is(429, "rate_limited") => Ok(KeyOutcome::TooMany),
        failure if failure.is(403, "forbidden") => Err(Failure::Suspended),
        failure => Err(failure),
    }
}
