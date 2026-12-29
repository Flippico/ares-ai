mod common;

use ares_license::{Decision, Invalid, PublicKey, State, decide, verify};
use common::{KEY_ID, MAC, PAYLOAD, PUBLIC_KEY, SIGNATURE, at, changed, example, key, outer};
use serde_json::json;

#[test]
fn accepts_the_example_of_the_service() {
    let license = verify(&example(), &key(), MAC).unwrap();
    assert_eq!(key().id(), KEY_ID);
    assert_eq!((license.state, license.version), (State::Active, 4));
    assert_eq!(license.features, ["prompt_check"]);
    assert_eq!(license.starts_at, 1_796_083_200);
    assert_eq!(license.ends_at, None);
    assert_eq!(license.issued_at, at("2026-12-25T10:00:00Z"));
    assert_eq!(
        license.check_again_before - license.issued_at,
        30 * 24 * 60 * 60
    );
    assert!(verify(&example(), &key(), &MAC.to_uppercase()).is_ok());
}

#[test]
fn refuses_what_the_service_did_not_sign() {
    let forged = PAYLOAD.replace("\"deviceLimit\":3", "\"deviceLimit\":9");
    assert_ne!(forged, PAYLOAD);
    for document in [
        outer(&forged, SIGNATURE, KEY_ID),
        outer(&format!("{PAYLOAD} "), SIGNATURE, KEY_ID),
        outer(PAYLOAD, "", KEY_ID),
        outer(PAYLOAD, SIGNATURE, "0000000000000000"),
    ] {
        let result = verify(&document, &key(), MAC);
        assert_eq!(result, Err(Invalid::Signature));
    }
    let other = PublicKey::from_base64("11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=").unwrap();
    assert_eq!(verify(&example(), &other, MAC), Err(Invalid::Signature));
}

#[test]
fn refuses_other_macs_and_other_documents() {
    let other = "00000000-0000-0000-0000-000000000004";
    assert_eq!(verify(&example(), &key(), other), Err(Invalid::OtherMac));
    for changes in [
        json!({ "type": "ares-ai/app-settings/v1" }),
        json!({ "issuedAt": "yesterday" }),
        json!({ "endsAt": 5 }),
    ] {
        let result = verify(&changed(changes), &key(), MAC);
        assert_eq!(result, Err(Invalid::Unreadable));
    }
    assert_eq!(verify(b"", &key(), MAC), Err(Invalid::Unreadable));
}

#[test]
fn only_an_active_license_runs_and_only_between_its_dates() {
    let decision = |changes, time| {
        let license = verify(&changed(changes), &key(), MAC).unwrap();
        decide(&license, at(time))
    };
    let now = "2026-12-25T12:00:00Z";
    for (state, expected) in [
        ("active", Decision::Allowed),
        ("suspended", Decision::Suspended),
        ("scheduled", Decision::NotStarted),
        ("expired", Decision::Ended),
        ("cancelled", Decision::Ended),
        ("replaced", Decision::Ended),
        ("paused", Decision::Damaged),
    ] {
        let decision = decision(json!({ "state": state }), now);
        assert_eq!(decision, expected, "{state}");
        assert_eq!(decision.is_allowed(), state == "active");
    }
    let end = json!({ "endsAt": now, "newField": true });
    assert_eq!(
        decision(end.clone(), "2026-12-25T11:59:59Z"),
        Decision::Allowed
    );
    assert_eq!(decision(end, now), Decision::Ended);
    let start = json!({ "startsAt": "2026-12-25T12:00:01Z" });
    assert_eq!(decision(start, now), Decision::NotStarted);
    let last = "2027-01-24T09:59:59Z";
    assert_eq!(decision(json!({}), last), Decision::Allowed);
    let offline = decision(json!({}), "2027-01-24T10:00:00Z");
    assert_eq!(offline, Decision::TooLongOffline);
}

#[test]
fn a_bad_key_is_no_key() {
    let zero = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    for text in ["", "AAAA", "***", zero, &PUBLIC_KEY[1..]] {
        assert!(PublicKey::from_base64(text).is_none(), "{text}");
    }
}
