//! Talks to the service of Ares AI about the account, the license and the app settings, and about
//! nothing else. Prompts, files and findings never come here.
//!
//! This Mac signs in with its own Ed25519 key. The user's token is needed only to add the Mac to
//! the license. It is kept in memory and wiped afterwards.

mod account;
mod client;
mod events;
mod failure;
mod keeper;
mod keys;
mod session;
mod settings;

pub use account::{Account, KeyOutcome, OtherMac, Phase, SignIn, SignOutOutcome};
pub use client::{Client, MacInfo, UserToken};
pub use failure::Failure;
pub use keeper::{run, wait_after};
pub use keys::{DeviceKey, KeyStore, Keychain};
pub use session::Session;
pub use settings::{AppSettings, KeyPrompt, Paywall, Plan, Text};
