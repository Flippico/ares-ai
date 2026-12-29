mod common;

use std::collections::BTreeSet;
use std::fs;
use std::sync::{Arc, Mutex};

use ares_account::{Approvals, skill_approvals};
use common::{Service, mac, session, user};
use tempfile::tempdir;

fn checksum(digit: char) -> String {
    digit.to_string().repeat(64)
}

fn count(digits: &str) -> Approvals {
    Approvals::Count(digits.chars().map(checksum).collect::<BTreeSet<_>>())
}

#[test]
fn counts_approvals_only_when_the_user_wants_it_and_takes_them_back() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let choice = Arc::new(Mutex::new(Approvals::TakeBack));
    let asked = Arc::clone(&choice);
    let (session, _) = session(&service, dir.path());
    let session = session.with_approvals(move || asked.lock().unwrap().clone());
    session.register(&user(), &mac()).unwrap();
    service.change(|answers| answers.others = vec![(checksum('a'), 11)]);
    let posts = || {
        let requests = service.requests();
        let posts = requests.iter();
        posts
            .filter(|line| *line == "POST /v1/device/skill-approvals")
            .count()
    };
    let approved = || {
        let mut all = Vec::new();
        service.change(|answers| all.clone_from(&answers.approved));
        all
    };

    session.refresh().unwrap();
    assert_eq!(posts(), 0, "nothing is sent without consent");
    assert_eq!(skill_approvals(dir.path())[&checksum('a')], 11);

    *choice.lock().unwrap() = count("ab");
    session.share_approvals().unwrap();
    session.refresh().unwrap();
    assert_eq!(posts(), 1, "each approval is sent once");
    assert_eq!(approved(), [checksum('a'), checksum('b')]);
    assert_eq!(skill_approvals(dir.path())[&checksum('a')], 12);

    // An update of a skill replaces its approval on this Mac.
    *choice.lock().unwrap() = count("ac");
    session.share_approvals().unwrap();
    assert_eq!(approved().len(), 3, "the older version stays counted");

    *choice.lock().unwrap() = Approvals::Unknown;
    session.share_approvals().unwrap();
    assert_eq!(approved().len(), 3);

    *choice.lock().unwrap() = Approvals::TakeBack;
    service.change(|answers| answers.is_down = true);
    assert!(session.share_approvals().is_err());
    service.change(|answers| answers.is_down = false);
    session.refresh().unwrap();
    assert!(approved().is_empty(), "a failed try is repeated");

    session.sign_out(false).unwrap();
    assert!(skill_approvals(dir.path()).is_empty());
    assert!(!dir.path().join("sent-approvals.json").exists());
}

#[test]
fn many_approvals_go_in_parts() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    let all: BTreeSet<String> = (0..1_001).map(|number| format!("{number:064x}")).collect();
    let session = session.with_approvals(move || Approvals::Count(all.clone()));
    session.register(&user(), &mac()).unwrap();
    session.refresh().unwrap();
    service.change(|answers| assert_eq!(answers.approved.len(), 1_001));
}

#[test]
fn a_wrong_list_changes_nothing() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    session.register(&user(), &mac()).unwrap();
    service.change(|answers| answers.others = vec![(checksum('a'), 7)]);
    session.refresh().unwrap();
    service.change(|answers| answers.proxy = Some((200, "<html>")));
    assert!(session.share_approvals().is_err());
    assert_eq!(skill_approvals(dir.path())[&checksum('a')], 7);
    fs::write(dir.path().join("skill-approvals.json"), "{").unwrap();
    assert!(skill_approvals(dir.path()).is_empty());
}
