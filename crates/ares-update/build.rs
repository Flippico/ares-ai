//! Builds the public half of the release key into the app. Its private half is only in the release
//! build, never at the service, so the service alone can't make a Mac run another program.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const KEY: &str = "ARES_UPDATE_PUBLIC_KEY";
/// Without it, the app installs no update.
const RELEASE_KEY: Option<&str> = Some("sYDAjUJBVm2ew+7xgadJfJVqi0XqcItDJ4zgJleaG1k=");

fn main() {
    println!("cargo:rerun-if-env-changed={KEY}");
    let own = std::env::var(KEY).ok().filter(|key| !key.trim().is_empty());
    let Some(key) = own.or_else(|| RELEASE_KEY.map(str::to_owned)) else {
        return;
    };
    let bytes = STANDARD.decode(key.trim()).unwrap_or_default();
    assert!(bytes.len() == 32, "{KEY} must be 32 bytes in base64");
    println!("cargo:rustc-env=ARES_BUILT_IN_UPDATE_KEY={}", key.trim());
}
