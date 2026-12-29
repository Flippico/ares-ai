mod common;

use std::fs;
use std::path::Path;

use ares_account::{SkillRating, Status, known_skills};
use common::{Service, mac, ratings, session, user};
use serde_json::{Value, json};
use tempfile::tempdir;

fn entry(digit: char, rating: &str) -> Value {
    json!({
        "kind": "skill", "checksum": digit.to_string().repeat(64), "removed": false,
        "name": "Notes", "rating": rating, "reason": "Seen.", "sourceUrl": null, "source": "admin"
    })
}

fn removal(digit: char) -> Value {
    json!({
        "kind": "skill", "checksum": digit.to_string().repeat(64), "removed": true,
        "name": null, "rating": null, "reason": null, "sourceUrl": null, "source": null
    })
}

/// The first digit of each checksum, with its status.
fn known(dir: &Path) -> Vec<(char, Status)> {
    let known = known_skills(dir).into_iter();
    known
        .map(|(checksum, rating)| (checksum.chars().next().unwrap(), rating.status))
        .collect()
}

#[test]
fn reads_every_page_and_then_only_changes() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    let mut tool = entry('d', "malicious");
    tool["kind"] = json!("tool");
    let mut from_ai = entry('c', "brand-new-word");
    from_ai["source"] = json!("ai");
    service.change(|answers| {
        answers.ratings = vec![
            ratings(
                0,
                2,
                true,
                json!([entry('a', "malicious"), entry('b', "safe")]),
            ),
            ratings(2, 4, false, json!([from_ai, tool])),
        ];
    });
    session.refresh().unwrap();
    let all = [
        ('a', Status::Malicious),
        ('b', Status::Safe),
        ('c', Status::Suspicious),
    ];
    assert_eq!(known(dir.path()), all);
    let expected = SkillRating {
        status: Status::Suspicious,
        reason: Some("Seen.".into()),
        is_from_ai: true,
    };
    assert_eq!(known_skills(dir.path())[&"c".repeat(64)], expected);

    let changes = json!([removal('a'), entry('b', "suspicious")]);
    service.change(|answers| {
        answers.ratings = vec![ratings(4, 6, false, changes)];
        answers.events = "event: ratings\ndata: {}\n\n".into();
    });
    service.requests();
    // The first read after connecting takes the changes, and the event asks for what follows.
    session.keep(&|| {}).unwrap();
    let left = [('b', Status::Suspicious), ('c', Status::Suspicious)];
    assert_eq!(known(dir.path()), left);
    let asked = service.requests();
    let asked: Vec<&str> = asked
        .iter()
        .filter_map(|line| line.strip_prefix("GET /v1/device/ratings?"))
        .collect();
    assert_eq!(asked[..2], ["after=4", "after=6"]);
    session.sign_out(false).unwrap();
    assert!(known(dir.path()).is_empty());
}

#[test]
fn reads_the_whole_list_again_when_the_service_does_not_know_the_revision() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    let first = ratings(0, 9, false, json!([entry('a', "safe")]));
    service.change(|answers| answers.ratings = vec![first]);
    session.refresh().unwrap();
    // The new list is not complete yet, so the old one stays.
    let start = ratings(0, 1, true, json!([entry('b', "malicious")]));
    service.change(|answers| answers.ratings = vec![start]);
    session.refresh().unwrap();
    assert_eq!(known(dir.path()), [('a', Status::Safe)]);
    let end = ratings(1, 2, false, json!([]));
    service.change(|answers| answers.ratings.push(end));
    session.refresh().unwrap();
    assert_eq!(known(dir.path()), [('b', Status::Malicious)]);
}

#[test]
fn a_wrong_page_changes_nothing_and_never_stops_the_license() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    let good = ratings(0, 1, false, json!([entry('a', "malicious")]));
    service.change(|answers| answers.ratings = vec![good]);
    session.refresh().unwrap();
    let page = ratings(1, 2, false, json!([removal('a')]));
    for (name, value) in [
        ("type", json!("ares-ai/license/v1")),
        ("deviceId", json!("00000000-0000-0000-0000-000000000009")),
        ("to", json!(0)),
        ("entries", json!("x")),
    ] {
        let mut wrong = page.clone();
        wrong[name] = value;
        service.change(|answers| answers.ratings = vec![wrong]);
        session.refresh().unwrap();
        assert_eq!(known(dir.path()), [('a', Status::Malicious)], "{name}");
    }
    // A page that doesn't move on would never end.
    let stuck = ratings(1, 1, true, json!([]));
    service.change(|answers| answers.ratings = vec![stuck]);
    session.refresh().unwrap();

    fs::write(dir.path().join("ratings.json"), "{").unwrap();
    assert!(known(dir.path()).is_empty(), "a damaged list is unknown");
}
