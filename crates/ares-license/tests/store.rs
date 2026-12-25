mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use ares_license::{Decision, SaveError, Store, is_checked, may_run, service_key, service_url};
use common::{MAC, at, changed, example, key};
use serde_json::json;
use tempfile::tempdir;

const LICENSE: &str = "license.json";
const SEEN: &str = "license-seen";

fn store(dir: &Path) -> Store {
    Store::new(dir, key(), MAC)
}

#[test]
fn keeps_the_document_as_it_came_and_private() {
    let root = tempdir().unwrap();
    let dir = root.path().join("ares");
    let store = store(&dir);
    let now = at("2026-12-25T12:00:00Z");
    assert_eq!(store.decide(now), Decision::NoLicense);
    store.save(&example()).unwrap();
    assert_eq!(store.decide(now), Decision::Allowed);
    assert_eq!(fs::read(dir.join(LICENSE)).unwrap(), example());
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join(LICENSE)), 0o600);
    assert_eq!(mode(&dir.join(SEEN)), 0o600);
}

#[test]
fn refuses_an_older_license() {
    let dir = tempdir().unwrap();
    let store = store(dir.path());
    let suspended = changed(json!({ "state": "suspended", "version": 5 }));
    store.save(&suspended).unwrap();
    let now = at("2026-12-25T12:00:00Z");
    assert_eq!(store.decide(now), Decision::Suspended);
    let earlier = json!({ "version": 5, "issuedAt": "2026-12-25T09:59:59Z" });
    for older in [example(), changed(earlier)] {
        assert!(matches!(store.save(&older), Err(SaveError::Older)));
    }
    assert_eq!(store.decide(now), Decision::Suspended);
    store.save(&suspended).unwrap();
    store.save(&changed(json!({ "version": 6 }))).unwrap();
    assert_eq!(store.decide(now), Decision::Allowed);
}

#[test]
fn a_clock_set_back_does_not_help() {
    let dir = tempdir().unwrap();
    let store = store(dir.path());
    let ends = json!({ "endsAt": "2026-12-26T10:00:00Z" });
    store.save(&changed(ends)).unwrap();
    let before = at("2026-12-01T00:00:01Z");
    assert_eq!(store.decide(before), Decision::Allowed);
    assert_eq!(store.decide(at("2026-12-27T00:00:00Z")), Decision::Ended);
    assert_eq!(store.decide(before), Decision::Ended);
}

#[test]
fn a_license_read_again_corrects_a_clock_set_forward() {
    let dir = tempdir().unwrap();
    let store = store(dir.path());
    store.save(&example()).unwrap();
    let wrong = at("2030-01-01T00:00:00Z");
    let right = at("2026-12-25T12:00:00Z");
    assert_eq!(store.decide(wrong), Decision::TooLongOffline);
    store.save(&example()).unwrap();
    assert_eq!(store.decide(right), Decision::TooLongOffline, "not new");
    let new = json!({ "issuedAt": "2026-12-25T11:00:00Z" });
    store.save(&changed(new)).unwrap();
    assert_eq!(store.decide(right), Decision::Allowed);
}

#[test]
fn damage_stops_ares_until_the_license_is_read_again() {
    let dir = tempdir().unwrap();
    let store = store(dir.path());
    let now = at("2026-12-25T12:00:00Z");
    for file in [LICENSE, SEEN] {
        store.save(&example()).unwrap();
        assert_eq!(store.decide(now), Decision::Allowed);
        fs::write(dir.path().join(file), "{").unwrap();
        assert_eq!(store.decide(now), Decision::Damaged, "{file}");
    }
    store.save(&example()).unwrap();
    fs::remove_file(dir.path().join(SEEN)).unwrap();
    assert_eq!(store.decide(now), Decision::Damaged);
    store.save(&example()).unwrap();
    let copied = Store::new(dir.path(), key(), "another-mac");
    assert_eq!(copied.decide(now), Decision::Damaged);
}

#[test]
fn is_fast_enough_for_every_tool_call() {
    let dir = tempdir().unwrap();
    let store = store(dir.path());
    store.save(&example()).unwrap();
    let now = at("2026-12-25T10:30:00Z");
    let start = Instant::now();
    for _ in 0..50 {
        assert_eq!(store.decide(now), Decision::Allowed);
    }
    let each = start.elapsed() / 50;
    println!("one decision: {each:?}");
    assert!(each < Duration::from_millis(20), "{each:?}");
}

#[test]
fn a_build_without_settings_runs_unchecked() {
    let dir = tempdir().unwrap();
    let decision = may_run(dir.path(), None);
    if is_checked() {
        assert!(service_key().is_some() && service_url().is_some());
        assert_eq!(decision, Decision::NoLicense);
    } else {
        assert!(service_key().is_none() && service_url().is_none());
        assert_eq!(decision, Decision::NotChecked);
        assert!(decision.is_allowed());
    }
}
