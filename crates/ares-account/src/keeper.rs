use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use ares_license::License;

use crate::{Failure, KeyStore, Session};

const DAY: u64 = 24 * 60 * 60;
const FIRST_WAIT: u64 = 60;
const LONGEST_WAIT: u64 = 6 * 60 * 60;
const RECONNECT: Duration = Duration::from_secs(5);

/// Keeps the license fresh for as long as `wake` has a sender. A message ends the wait, for
/// example after a sign-in. `changed` runs when the saved files or the last failure may be new.
pub fn run<K: KeyStore>(
    session: &Session<K>,
    wake: &Receiver<()>,
    changed: &dyn Fn(),
    report: &dyn Fn(Option<&Failure>),
) {
    let mut failures = 0;
    loop {
        let result = session.keep(&|| {
            report(None);
            changed();
        });
        let wait = match &result {
            Ok(()) => {
                failures = 0;
                RECONNECT
            }
            Err(Failure::SignedOut) => match session.refresh_public_settings() {
                Ok(()) => {
                    failures = 0;
                    changed();
                    Duration::from_secs(DAY)
                }
                Err(_) => {
                    failures += 1;
                    wait_after(failures, random())
                }
            },
            Err(failure) => {
                failures += 1;
                report(Some(failure));
                changed();
                wait_after(failures, random())
            }
        };
        if wake.recv_timeout(wait) == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
}

/// Doubles from a minute to six hours. `spread` adds up to a quarter, so that not all Macs come
/// back at the same moment after the service was down.
pub fn wait_after(failures: u32, spread: u8) -> Duration {
    let doubled = FIRST_WAIT << failures.saturating_sub(1).min(16);
    let wait = doubled.min(LONGEST_WAIT);
    Duration::from_secs(wait + wait * u64::from(spread) / 1024)
}

/// Until the license starts or ends, a day at most.
pub(crate) fn until_next_date(license: Option<&License>, now: i64) -> Duration {
    let dates = license.map(|license| [Some(license.starts_at), license.ends_at]);
    let dates = dates.into_iter().flatten().flatten();
    let next = dates.filter(|date| *date > now).min();
    let seconds = next.map_or(DAY, |date| date.abs_diff(now) + 1);
    Duration::from_secs(seconds.min(DAY))
}

fn random() -> u8 {
    let mut byte = [0];
    match getrandom::fill(&mut byte) {
        Ok(()) => byte[0],
        Err(_) => 0,
    }
}
