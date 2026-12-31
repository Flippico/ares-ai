//! Installs a new version of Ares AI. A release counts only with a signature of the release key
//! over its version and its checksum, so neither the service nor the network can change it, and an
//! older version can't pass as a newer one.

mod install;
mod problem;
mod release;

pub use install::{bundle_of, install};
pub use problem::Problem;
pub use release::{Release, Signed, Version, release_key};
