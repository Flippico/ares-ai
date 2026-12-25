mod common;

use ares_account::{AppSettings, KeyPrompt, Paywall, wait_after};
use common::{Service, session};
use serde_json::{Value, json};
use tempfile::tempdir;

/// Saves settings from before the sign-in, and reads them back.
fn settings(changes: Value) -> AppSettings {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    service.change(|answers| {
        answers.settings["deviceId"] = Value::Null;
        for (name, value) in changes.as_object().unwrap() {
            answers.settings[name] = value.clone();
        }
    });
    let _ = session.refresh_public_settings();
    session.settings()
}

#[test]
fn reads_known_values_and_plays_safe_with_others() {
    let known = settings(json!({}));
    assert_eq!(known.key_prompt, KeyPrompt::Required);
    assert_eq!(known.paywall, Paywall::OnStartRequired);
    let unknown = settings(json!({ "licenseKeyPrompt": "always", "paywall": "everywhere" }));
    assert_eq!(unknown, AppSettings::default());
    assert_eq!(unknown.key_prompt, KeyPrompt::Optional);
    assert_eq!(unknown.paywall, Paywall::Off);
    let other_mac = json!({ "deviceId": common::MAC });
    let other_type = json!({ "type": "ares-ai/license/v1" });
    for wrong in [other_mac, other_type, json!({ "version": "x" })] {
        assert_eq!(settings(wrong), AppSettings::default());
    }
}

#[test]
fn opens_only_our_own_pages() {
    let address = |url: &str| {
        let settings = settings(json!({ "buttonUrl": url }));
        settings.renew_address("ares.example").map(String::from)
    };
    for good in [
        "https://ares.example/renew",
        "https://pay.ares.example/renew?plan=pro",
    ] {
        assert_eq!(address(good).as_deref(), Some(good));
    }
    for bad in [
        "http://ares.example/",
        "https://evil.example/",
        "https://notares.example/",
        "https://ares.example.evil.example/",
        "https://ares.example@evil.example/",
        "https://user@ares.example/",
        "https://ares.example:8443/",
        "file:///Applications",
        "ares.example",
    ] {
        assert_eq!(address(bad), None, "{bad}");
    }
    assert_eq!(AppSettings::default().renew_address("ares.example"), None);
}

#[test]
fn support_is_a_page_or_a_mail_address_of_ours() {
    let address = |url: &str| {
        let settings = settings(json!({ "supportUrl": url }));
        settings.support_address("ares.example").map(String::from)
    };
    for good in [
        "https://ares.example/help",
        "mailto:help@ares.example",
        "mailto:help.pl+mac@mail.ares.example",
    ] {
        assert_eq!(address(good).as_deref(), Some(good));
    }
    for bad in [
        "http://ares.example/help",
        "https://evil.example/",
        "mailto:help@evil.example",
        "mailto:help@notares.example",
        "mailto:help@ares.example?cc=x@evil.example",
        "mailto:help@ares.example?attach=/etc/passwd",
        "mailto:x@evil.example,help@ares.example",
        "mailto:x%40evil.example%2Chelp@ares.example",
        "mailto:@ares.example",
        "mailto:help",
        "file:///Applications",
    ] {
        assert_eq!(address(bad), None, "{bad}");
    }
    assert_eq!(settings(json!({})).support_address("ares.example"), None);
}

#[test]
fn takes_the_text_of_the_language_or_english() {
    let texts = json!({ "texts": { "en": { "title": "Renew" }, "pl": { "title": "Odnów" } } });
    let settings = settings(texts);
    let title = |language| settings.text(language).title.unwrap();
    assert_eq!(title("pl-PL"), "Odnów");
    assert_eq!(title("de"), "Renew");
    assert_eq!(AppSettings::default().text("en").title, None);
}

#[test]
fn waits_longer_after_each_failure() {
    let seconds = |failures| wait_after(failures, 0).as_secs();
    assert_eq!([1, 2, 3].map(seconds), [60, 120, 240]);
    assert_eq!([9, 40, u32::MAX].map(seconds), [15360, 21600, 21600]);
    assert_eq!(wait_after(1, 255).as_secs(), 74);
}
