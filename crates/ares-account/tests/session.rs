mod common;

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ares_account::{Failure, KeyPrompt};
use ares_license::{Decision, device_id};
use common::{MAC, Service, mac, seconds_from_now, session, user};
use serde_json::json;
use tempfile::tempdir;

fn files(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names.filter(|name| name != "license.lock").collect();
    names.sort();
    names
}

#[test]
fn signs_in_reads_the_license_and_signs_out() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, keys) = session(&service, dir.path());
    assert!(matches!(session.refresh(), Err(Failure::SignedOut)));
    session.register(&user(), &mac()).unwrap();
    assert_eq!(session.permit().decision, Decision::NoLicense);
    session.refresh().unwrap();
    assert_eq!(session.permit().decision, Decision::Allowed);
    assert_eq!(session.settings().key_prompt, KeyPrompt::Required);
    let all = [
        "app-settings.json",
        "device-id",
        "license-seen",
        "license.json",
        "skill-approvals.json",
    ];
    assert_eq!(files(dir.path()), all);
    for name in all {
        let text = fs::read_to_string(dir.path().join(name)).unwrap();
        assert!(!text.contains("-token"), "{name}");
    }
    session.sign_out(false).unwrap();
    assert_eq!(service.requests().last().unwrap(), "DELETE /v1/device");
    assert!(files(dir.path()).is_empty() && keys.is_empty());
    assert_eq!(session.permit().decision, Decision::NoLicense);
}

#[test]
fn asks_for_a_key_and_takes_it_in_the_same_sign_in() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, keys) = session(&service, dir.path());
    service.change(|answers| answers.needs_key = true);
    let user = user();
    let failure = session.register(&user, &mac()).unwrap_err();
    assert!(failure.needs_key());
    assert!(keys.is_empty(), "nothing is made before there is a license");
    let failure = session.claim(&user, "ARES-BAD", false).unwrap_err();
    assert!(!failure.needs_key() && !failure.to_string().contains("ARES-BAD"));
    session.claim(&user, "ARES-GOOD", false).unwrap();
    session.register(&user, &mac()).unwrap();
    assert!(session.is_signed_in());
}

#[test]
fn a_failure_never_deletes_the_license() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    session.refresh().unwrap();
    let before = fs::read(dir.path().join("license.json")).unwrap();
    service.change(|answers| answers.is_down = true);
    assert!(session.refresh().is_err() && session.sign_out(false).is_err());
    service.change(|answers| {
        answers.is_down = false;
        answers.license["deviceId"] = json!("00000000-0000-0000-0000-000000000009");
    });
    assert!(matches!(session.refresh(), Err(Failure::License(_))));
    service.change(|answers| {
        answers.license["deviceId"] = json!(MAC);
        answers.license["version"] = json!(0);
    });
    assert!(matches!(session.refresh(), Err(Failure::License(_))));
    assert_eq!(fs::read(dir.path().join("license.json")).unwrap(), before);
    assert_eq!(session.permit().decision, Decision::Allowed);
    service.change(|answers| answers.is_down = true);
    session.sign_out(true).unwrap();
    assert!(files(dir.path()).is_empty());
}

#[test]
fn a_removed_mac_forgets_everything() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, keys) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    session.refresh().unwrap();
    service.change(|answers| answers.is_removed = true);
    assert!(matches!(session.refresh(), Err(Failure::Removed)));
    assert!(files(dir.path()).is_empty() && keys.is_empty());
}

#[test]
fn a_refusal_from_a_proxy_is_not_a_removal() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, keys) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    session.refresh().unwrap();
    let texts = [
        "",
        "<h1>403 Forbidden</h1>",
        r#""forbidden""#,
        r#"{"error":"blocked"}"#,
        r#"{"message":"forbidden"}"#,
    ];
    for (status, text) in texts
        .map(|text| (403, text))
        .into_iter()
        .chain([(200, "{}")])
    {
        service.change(|answers| answers.proxy = Some((status, text)));
        let failure = session.refresh().unwrap_err();
        assert!(!matches!(failure, Failure::Removed), "{text}");
    }
    assert!(!keys.is_empty() && session.is_signed_in());
    assert_eq!(session.permit().decision, Decision::Allowed);
}

#[test]
fn hears_about_changes() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    let count = Cell::new(0);
    let changed = || count.set(count.get() + 1);
    service.change(|answers| {
        let events = ": keep\n\nevent: ratings\ndata: {}\n\nevent: changed\ndata: {}\n\n";
        answers.events = events.into();
    });
    session.keep(&changed).unwrap();
    assert_eq!(
        count.get(),
        3,
        "on connecting, for the list and for the license"
    );
    let license = |line: &&String| *line == "GET /v1/device/license";
    assert_eq!(service.requests().iter().filter(license).count(), 2);
    service.change(|answers| answers.events = "event: removed\ndata: {}\n\n".into());
    assert!(matches!(session.keep(&changed), Err(Failure::Removed)));
    assert_eq!(device_id(dir.path()).unwrap(), None);
}

#[test]
fn answers_each_ping_and_goes_on_when_that_fails() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    let count = Cell::new(0);
    let changed = || count.set(count.get() + 1);
    let ping = "event: ping\ndata: {}\n\n";
    let events = format!("{ping}{ping}event: changed\ndata: {{}}\n\n");
    service.change(|answers| answers.events = events);
    let pongs = || {
        let requests = service.requests();
        let pong = |line: &&String| *line == "POST /v1/device/pong";
        requests.iter().filter(pong).count()
    };
    session.keep(&changed).unwrap();
    assert_eq!(pongs(), 2);
    assert_eq!(count.get(), 2, "a ping changes nothing");
    service.change(|answers| answers.refuses_pongs = true);
    session.keep(&changed).unwrap();
    assert_eq!((pongs(), count.get()), (2, 4));
}

#[test]
fn hears_about_an_update_when_it_connects_and_after_each_change() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    let offers = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&offers);
    let session = session.with_updates(move |offer| heard.lock().unwrap().push(offer));
    session.register(&user(), &mac()).unwrap();
    let ping = "event: ping\ndata: {}\n\n";
    service.change(|answers| {
        answers.events = format!("{ping}event: changed\ndata: {{}}\n\n{ping}");
    });
    session.keep(&|| {}).unwrap();
    assert!(offers.lock().unwrap().is_empty());

    service.change(|answers| {
        answers.update =
            json!({ "version": "0.9.0", "sha256": "ab", "size": 3, "signature": "cd" });
        answers.archive = b"app".to_vec();
    });
    session.keep(&|| {}).unwrap();
    let heard = std::mem::take(&mut *offers.lock().unwrap());
    assert_eq!(heard.len(), 2);
    assert_eq!((heard[0].version.as_str(), heard[0].size), ("0.9.0", 3));
    assert_eq!(session.download_update(3).unwrap(), b"app");
    assert!(session.download_update(2).is_err(), "more than was signed");

    session.report_update_failure("not_writable").unwrap();
    service.change(|answers| {
        assert_eq!(answers.update_failure.as_deref(), Some("not_writable"));
        answers.update = json!("damaged");
    });
    session.keep(&|| {}).unwrap();
    assert!(offers.lock().unwrap().is_empty());
}

#[test]
fn an_ended_license_is_seen_when_it_is_read() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    service.change(|answers| answers.license["endsAt"] = json!(seconds_from_now(-5)));
    session.refresh().unwrap();
    assert_eq!(session.permit().decision, Decision::Ended);
}

#[test]
fn an_unreachable_service_is_offline() {
    let (mut service, dir) = (Service::start(), tempdir().unwrap());
    service.url = "http://127.0.0.1:1".into();
    let (session, _) = session(&service, dir.path());
    let failure = session.register(&user(), &mac()).unwrap_err();
    assert!(matches!(failure, Failure::Offline));
}
