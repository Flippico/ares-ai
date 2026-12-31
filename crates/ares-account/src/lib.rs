//! Talks to the service of Ares AI about the account, the license, the app settings and the list
//! of known skills, and about nothing else. Prompts, files and findings never come here. The list
//! is read as a whole, so the service doesn't learn which skills are on this Mac. Only when the
//! user agrees to have approvals counted, it gets the checksums of the approved skills.
//! While the app is connected, it answers pings with its version. It also asks whether an admin wants
//! this Mac to install a new version, but doesn't check or install it.
//!
//! This Mac signs in with its own Ed25519 key. The user's token is needed only to add the Mac to
//! the license. It is kept in memory and wiped afterwards.

mod account;
mod approvals;
mod browser;
mod client;
mod events;
mod failure;
mod keeper;
mod keys;
mod ratings;
mod session;
mod settings;

pub use account::{Account, KeyOutcome, OtherMac, Phase, SignIn, SignOutOutcome};
pub use approvals::skill_approvals;
pub use browser::BrowserSignIn;
pub use client::{Client, MacInfo, OfferedUpdate, UserToken};
pub use failure::Failure;
pub use keeper::{run, wait_after};
pub use keys::{DeviceKey, KeyStore, Keychain};
pub use ratings::{SkillRating, Status, known_skills};
pub use session::{Approvals, Session};
pub use settings::{AppSettings, KeyPrompt, Paywall, Plan, Text};
