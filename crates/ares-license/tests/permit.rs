mod common;

use std::fs;

use ares_license::{
    Decision, Feature, Store, device_id, forget, is_checked, link_host, permit, save_device_id,
    service_key, service_url,
};
use common::{MAC, at, changed, example, key};
use serde_json::json;
use tempfile::tempdir;

#[test]
fn a_feature_works_only_when_an_active_license_lists_it() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path(), key(), MAC);
    let now = at("2026-12-25T12:00:00Z");
    assert!(!store.permit(now).allows(Feature::PromptCheck));
    store.save(&example()).unwrap();
    let permit = store.permit(now);
    assert!(permit.allows(Feature::PromptCheck));
    assert!(!permit.allows(Feature::Masking));
    let suspended = json!({ "state": "suspended", "version": 5, "features": ["masking"] });
    store.save(&changed(suspended)).unwrap();
    let permit = store.permit(now);
    assert_eq!(permit.decision, Decision::Suspended);
    assert!(!permit.allows(Feature::Masking));
    assert_eq!(permit.license.unwrap().plan, "Testing");
}

#[test]
fn the_device_id_is_kept_until_this_mac_is_forgotten() {
    let dir = tempdir().unwrap();
    assert_eq!(device_id(dir.path()).unwrap(), None);
    for wrong in ["", "x", "../../../../../../../etc/passwd-1234", &MAC[1..]] {
        assert!(save_device_id(dir.path(), wrong).is_err(), "{wrong}");
    }
    save_device_id(dir.path(), MAC).unwrap();
    assert_eq!(device_id(dir.path()).unwrap().as_deref(), Some(MAC));
    let store = Store::new(dir.path(), key(), MAC);
    store.save(&example()).unwrap();
    forget(dir.path()).unwrap();
    forget(dir.path()).unwrap();
    assert_eq!(device_id(dir.path()).unwrap(), None);
    let now = at("2026-12-25T12:00:00Z");
    assert_eq!(store.decide(now), Decision::NoLicense);
    fs::write(dir.path().join("device-id"), "x").unwrap();
    assert!(device_id(dir.path()).is_err());
}

#[test]
fn only_a_test_build_without_settings_runs_unchecked() {
    let dir = tempdir().unwrap();
    let settings = [service_url(), link_host()];
    if is_checked() {
        assert!(service_key().is_some());
        assert!(settings.iter().all(Option::is_some));
        assert_eq!(permit(dir.path()).decision, Decision::NoLicense);
        assert!(!permit(dir.path()).allows(Feature::Masking));
    } else {
        assert!(service_key().is_none());
        assert!(settings.iter().all(Option::is_none));
        assert_eq!(permit(dir.path()).decision, Decision::NotChecked);
        assert!(permit(dir.path()).allows(Feature::Masking));
    }
}
