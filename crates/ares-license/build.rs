//! Refuses to build with a part of the license settings, and a release without them.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const URL: &str = "ARES_API_URL";
const KEY: &str = "ARES_LICENSE_PUBLIC_KEY";
const LINK_HOST: &str = "ARES_LINK_HOST";
const RELEASE: &str = "ARES_RELEASE";
/// Allows the key of the example, for tests that sign their own licenses.
const TEST_BUILD: &str = "ARES_TEST_BUILD";
/// The key of the example license. Its private half is public, so only test builds take it.
const EXAMPLE_KEY: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";

fn main() {
    for name in [URL, KEY, LINK_HOST, RELEASE, TEST_BUILD] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let is_release = setting(RELEASE).is_some();
    // Anyone can sign a license for such a build, so it is never optimized and never a release.
    let is_debug = std::env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let is_test = setting(TEST_BUILD).is_some() && is_debug && !is_release;
    match (setting(URL), setting(KEY), setting(LINK_HOST)) {
        (None, None, None) if !is_release => {}
        (Some(url), Some(key), Some(host)) => {
            assert!(
                url.starts_with("https://"),
                "{URL} must be an https address"
            );
            let bytes = STANDARD.decode(&key).unwrap_or_default();
            assert!(bytes.len() == 32, "{KEY} must be 32 bytes in base64");
            assert!(
                key != EXAMPLE_KEY || is_test,
                "{KEY} is the key of the example"
            );
            let is_host = |c| matches!(c, 'a'..='z' | '0'..='9' | '.' | '-');
            assert!(
                host.contains('.') && host.chars().all(is_host),
                "{LINK_HOST} must be a domain"
            );
            println!("cargo:rustc-env=ARES_BUILT_IN_URL={url}");
            println!("cargo:rustc-env=ARES_BUILT_IN_LINK_HOST={host}");
            println!("cargo:rustc-env=ARES_BUILT_IN_KEY={key}");
        }
        _ if is_release => panic!("A release needs {URL}, {KEY} and {LINK_HOST}"),
        _ => panic!("Set {URL}, {KEY} and {LINK_HOST}, or none of them"),
    }
}

fn setting(name: &str) -> Option<String> {
    let value = std::env::var(name).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}
