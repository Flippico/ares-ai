//! Refuses to build with half of the license settings, and a release without them.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const URL: &str = "ARES_API_URL";
const KEY: &str = "ARES_LICENSE_PUBLIC_KEY";
const RELEASE: &str = "ARES_RELEASE";
/// The key of the example in the README of the service. Its private half is public.
const EXAMPLE_KEY: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";

fn main() {
    for name in [URL, KEY, RELEASE] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let is_release = setting(RELEASE).is_some();
    match (setting(URL), setting(KEY)) {
        (None, None) if !is_release => {}
        (Some(url), Some(key)) => {
            assert!(
                url.starts_with("https://"),
                "{URL} must be an https address"
            );
            let bytes = STANDARD.decode(&key).unwrap_or_default();
            assert!(bytes.len() == 32, "{KEY} must be 32 bytes in base64");
            assert!(key != EXAMPLE_KEY, "{KEY} is the key of the example");
            println!("cargo:rustc-env=ARES_BUILT_IN_URL={url}");
            println!("cargo:rustc-env=ARES_BUILT_IN_KEY={key}");
        }
        _ if is_release => panic!("A release needs {URL} and {KEY}"),
        _ => panic!("Set both {URL} and {KEY}, or neither"),
    }
}

fn setting(name: &str) -> Option<String> {
    let value = std::env::var(name).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}
