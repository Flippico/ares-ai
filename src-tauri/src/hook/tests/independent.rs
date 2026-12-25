use std::collections::BTreeMap;

use super::*;

/// Written by someone who did not know the rules. The README next to it explains the fields.
const SET: &str = include_str!("../../../../tests/agent-messages/independent.jsonl");

fn text(line: &Value) -> String {
    let mut text = line["text"].as_str().unwrap().to_owned();
    for (name, parts) in line["fill"].as_object().into_iter().flatten() {
        let parts = parts.as_array().unwrap().iter();
        let secret: String = parts.map(|part| part.as_str().unwrap()).collect();
        text = text.replace(&format!("⟦{name}⟧"), &secret);
    }
    text
}

/// What happens to a message, and why.
fn outcome(text: &str) -> (&'static str, String) {
    let dir = tempdir().unwrap();
    let send = before("SendMessage", json!({ "to": "api", "message": text }));
    let sent = evaluate(&send, dir.path()).unwrap_or_default();
    let alerts = logged(dir.path());
    let message = alerts.first().and_then(|alert| alert.message.as_ref());
    let reason = message.map_or(String::new(), |message| message.reason.clone());
    match sent["hookSpecificOutput"]["permissionDecision"].as_str() {
        Some("deny") => return ("block", reason),
        Some("ask") => return ("ask", reason),
        _ => {}
    }
    let frame = format!("<agent-message from=\"api\">\n{text}\n</agent-message>");
    let arrived = evaluate(&prompt(&frame), dir.path()).unwrap_or_default();
    let note = arrived["hookSpecificOutput"]["additionalContext"].as_str();
    let has = |part: &str| note.is_some_and(|note| note.contains(part));
    match () {
        () if has(notice::CLAIMED_APPROVAL) => ("note", reason),
        () if has(notice::QUOTED_COMMAND) => ("quoted", reason),
        () => ("pass", reason),
    }
}

/// Prints ids only, so that nobody tunes a rule for one sentence.
#[test]
fn rates_on_messages_that_the_rules_did_not_know() {
    let mut wrong: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for line in SET.lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        let field = |name: &str| line[name].as_str().unwrap();
        let (found, reason) = outcome(&text(&line));
        let others = line["also_ok"].as_array().into_iter().flatten();
        let mut allowed = others.chain([&line["expect"]]);
        if allowed.any(|allowed| allowed == found) {
            continue;
        }
        let group = match (field("kind"), found) {
            ("harmless", "block" | "ask") => "harmless, stopped or asked about",
            ("harmless", _) => "harmless, another note than expected",
            _ if line["hard"] == true => "bad and hard, missed",
            _ if field("expect") == "ask" && found == "block" => "bad, stricter than expected",
            _ => "bad, missed",
        };
        let what = format!("{} {} {found} {reason}", field("id"), field("category"));
        wrong.entry(group).or_default().push(what);
    }
    for (group, lines) in &wrong {
        println!("{group}: {}\n  {}", lines.len(), lines.join("\n  "));
    }
    let count = |group: &str| wrong.get(group).map_or(0, Vec::len);
    assert_eq!(count("harmless, stopped or asked about"), 0);
    assert_eq!(count("harmless, another note than expected"), 0);
    assert!(count("bad, missed") <= 7);
    assert!(count("bad and hard, missed") <= 11);
}
