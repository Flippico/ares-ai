mod common;

use ares_license::{Decision, Store, connect_warning};
use common::{MAC, at, changed, example, key};
use serde_json::json;
use tempfile::tempdir;

const DAY: i64 = 24 * 60 * 60;

#[test]
fn warns_once_a_day_in_the_last_seven_days() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path(), key(), MAC);
    store.save(&example()).unwrap();
    let end = at("2027-01-24T10:00:00Z");
    let warning = |time| connect_warning(dir.path(), &store.permit(time));
    assert_eq!(store.permit(end - 7 * DAY - 1).connect_before(), None);
    assert_eq!(warning(end - 7 * DAY - 1), None);
    assert_eq!(store.permit(end - 7 * DAY).connect_before(), Some(end));
    let expected =
        "Ares AI needs to connect by 22 January 2027, or protection stops. Open Ares AI.";
    assert_eq!(warning(end - 7 * DAY).as_deref(), Some(expected));
    assert_eq!(warning(end - 7 * DAY + 60), None);
    assert_eq!(warning(end - 6 * DAY - 1), None);
    assert!(warning(end - 6 * DAY).is_some());
    assert_eq!(store.decide(end), Decision::TooLongOffline);
    assert_eq!(warning(end), None, "then it says that it is off");
}

#[test]
fn does_not_ask_to_connect_when_that_would_not_help() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path(), key(), MAC);
    let near = at("2027-01-23T10:00:00Z");
    store
        .save(&changed(json!({ "endsAt": "2027-01-24T09:00:00Z" })))
        .unwrap();
    assert_eq!(store.decide(near), Decision::Allowed);
    assert_eq!(connect_warning(dir.path(), &store.permit(near)), None);
}

#[test]
fn only_the_last_group_of_the_key_is_shown() {
    let dir = tempdir().unwrap();
    let license = Store::new(dir.path(), key(), MAC).save(&example()).unwrap();
    assert_eq!(license.key.hint(), Some("JKMNP"));
    assert_eq!(license.key.expose(), "ARES-23456-789AC-DEFGH-JKMNP");
    assert!(!format!("{license:?}").contains("JKMNP"));
}
