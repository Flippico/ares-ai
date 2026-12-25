//! Decides whether Ares AI may run, from the license that the service signed. No network.
//!
//! A license counts only on the Mac it was signed for. The time never goes back: it is the
//! latest of the Mac's clock, the moment the service signed the license, and the latest time that
//! Ares AI saw. That time is saved at most once an hour, because this runs with every tool call.
//!
//! What can't be noticed on the Mac alone:
//!
//! - A clock that is set back by up to an hour, or set back again and again. The time then stands
//!   still instead of going back, and so does the end of the license.
//! - Older copies of both files, for example from a backup, together with a clock that is set
//!   back. Deleting both files and saving an older license is the same.
//! - A copy of the files on another Mac that also claims to be the first one. The device key in
//!   the Keychain will prevent that when the license is read again, not before.
//! - A changed app, or a hook that was removed from Claude Code.
//! - A suspended license, until the app reads it. Without contact this takes up to 30 days.

mod built_in;
mod decision;
mod device;
mod document;
mod files;
mod key;
mod license_key;
mod permit;
mod store;
mod warning;

pub use built_in::{is_checked, link_host, service_key, service_url};
pub use decision::{Decision, decide};
pub use device::{device_id, forget, save_device_id};
pub use document::{Invalid, License, State, open_document, seconds, verify};
pub use files::{read_file, remove_file, replace_file};
pub use key::PublicKey;
pub use license_key::LicenseKey;
pub use permit::{Feature, Permit, may_run, may_use, now, permit};
pub use store::{SaveError, Store};
pub use warning::connect_warning;
