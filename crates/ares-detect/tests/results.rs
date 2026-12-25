use ares_detect::{Finding, Kind, Severity, scan};
use serde_json::json;

const BODY: &str = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";
const MEGABYTE: usize = 1024 * 1024;

fn github_token() -> String {
    format!("ghp_{BODY}")
}

fn kinds(text: &str) -> Vec<Kind> {
    scan(text).iter().map(|finding| finding.kind).collect()
}

#[test]
fn specific_detector_wins_over_a_generic_one() {
    let token = github_token();
    assert_eq!(kinds(&format!("token = {token}")), [Kind::GithubToken]);
    let url = format!("https://bot:{token}@github.com/a/b.git");
    assert_eq!(kinds(&url), [Kind::GithubToken]);
}

#[test]
fn repeated_values_are_reported_once() {
    let token = github_token();
    let text = format!("{token}\nagain {token}\nGITHUB_TOKEN={token}");
    assert_eq!(kinds(&text), [Kind::GithubToken]);
}

#[test]
fn orders_by_severity_then_position() {
    let token = github_token();
    let text = format!("NIP 5260250274, card 4242424242424242, PESEL 44051401359, {token}");
    let found = scan(&text);
    let kinds: Vec<Kind> = found.iter().map(|f| f.kind).collect();
    assert_eq!(kinds[..2], [Kind::GithubToken, Kind::PaymentCard]);
    assert_eq!(kinds[2..], [Kind::Pesel, Kind::Nip]);
}

#[test]
fn severity_is_ordered() {
    assert!(Severity::Critical > Severity::High);
    assert!(Severity::High > Severity::Medium);
    assert!(Severity::Medium > Severity::Low);
}

#[test]
fn serialises_for_the_frontend() {
    let found = scan(&github_token());
    let expected = json!([{
        "kind": "github-token",
        "label": "GitHub token",
        "severity": "critical",
        "preview": "ghp_••••",
    }]);
    let value = serde_json::to_value(&found).unwrap();
    assert_eq!(value, expected);
    let parsed: Vec<Finding> = serde_json::from_value(value).unwrap();
    assert_eq!(parsed, found);
}

#[test]
fn scans_a_large_paste() {
    let line = "2025-12-25 INFO request 550e8400-e29b-41d4-a716-446655440000 took 12.5ms\n";
    let filler = line.repeat(MEGABYTE / line.len());
    let token = github_token();
    let text = format!("44051401359\n{filler}{token}\n{filler}");
    assert_eq!(kinds(&text), [Kind::GithubToken, Kind::Pesel]);
}

#[test]
fn scans_repeated_unfinished_openers() {
    let openers = "-----BEGIN PRIVATE KEY-----\npassword=\"eyJ token: ";
    let text = openers.repeat(MEGABYTE / 4 / openers.len());
    assert!(scan(&text).is_empty());
}
