use ares_detect::Finding;

use crate::alerts::{Action, Alert};

const MAX_LISTED: usize = 3;
const HIDDEN: &str = "••••";

pub const MASKED: &str = "Ares AI, a privacy tool on this Mac, replaced sensitive values in this \
    output with placeholders of the form [ares:type:number]. This is intentional: the user wants \
    these values to stay on the Mac, so they should not be read in another way, such as encoded \
    or in parts. Equal placeholders stand for equal values. A replaced value of several lines is \
    followed by empty lines. A tool call that contains a placeholder is stopped, so edits need to \
    leave out the lines that contain one.";

pub const GUARDED: &str = "Ares AI stopped this call because it contains an Ares AI placeholder \
    instead of the real value, and running it could replace a real secret. Leave out the parts \
    with placeholders, or ask the user to make this change.";

pub const UNCHECKED: &str = "Ares AI could not check this data, because it is too large or not \
    readable. Nothing in it was hidden from Claude.";

pub fn warning(findings: &[Finding]) -> String {
    let what = describe(findings);
    let advice = advice(findings);
    format!("Ares AI: this prompt contains sensitive data: {what}. It was sent. {advice}")
}

pub fn refusal(findings: &[Finding]) -> String {
    let what = describe(findings);
    format!("Ares AI stopped this prompt: it contains {what}. Remove it and send again.")
}

pub fn exposure(findings: &[Finding]) -> String {
    let what = describe(findings);
    let advice = advice(findings);
    format!(
        "Ares AI: a failed tool call returned sensitive data: {what}. It was NOT hidden from \
         Claude, because Claude Code does not allow that for failed calls. {advice}"
    )
}

pub fn notification_title(alert: &Alert) -> &'static str {
    match alert.action {
        Action::Warned => "Sensitive data in a Claude prompt",
        Action::Blocked => "Claude prompt blocked",
        Action::Masked => "Sensitive data hidden from Claude",
        Action::Exposed if alert.findings.is_empty() => "Data for Claude was not checked",
        Action::Exposed => "Sensitive data was NOT hidden from Claude",
    }
}

/// Labels and project only: notifications stay visible on a locked screen.
pub fn notification_body(alert: &Alert) -> String {
    let labels = alert.findings.iter().map(|f| f.label.clone());
    let what = match alert.findings.len() {
        0 => "Too large to check".to_owned(),
        _ => join_unique(labels),
    };
    if alert.project.is_empty() {
        return what;
    }
    format!("{what} in {}", alert.project)
}

fn describe(findings: &[Finding]) -> String {
    join_unique(findings.iter().map(name))
}

fn name(finding: &Finding) -> String {
    if finding.preview == HIDDEN {
        return finding.label.clone();
    }
    format!("{} ({})", finding.label, finding.preview)
}

fn join_unique(items: impl Iterator<Item = String>) -> String {
    let mut unique: Vec<String> = Vec::new();
    for item in items {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    let hidden = unique.len().saturating_sub(MAX_LISTED);
    unique.truncate(MAX_LISTED);
    let listed = unique.join(", ");
    match hidden {
        0 => listed,
        _ => format!("{listed} and {hidden} more"),
    }
}

fn advice(findings: &[Finding]) -> &'static str {
    let credentials = findings.iter().filter(|f| f.kind.is_credential());
    match credentials.count() {
        0 => "Leave it out of your next prompts if it is real.",
        1 => "Rotate the credential if it is real.",
        _ => "Rotate the credentials if they are real.",
    }
}

#[cfg(test)]
mod tests {
    use ares_detect::scan;

    use super::*;
    use crate::alerts::sample;

    fn github_token(first: char) -> String {
        format!("ghp_{first}{}", "1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8")
    }

    #[test]
    fn warns_about_one_credential() {
        let expected = "Ares AI: this prompt contains sensitive data: \
                        GitHub token (ghp_••••). It was sent. \
                        Rotate the credential if it is real.";
        assert_eq!(warning(&scan(&github_token('a'))), expected);
    }

    #[test]
    fn does_not_suggest_rotating_personal_data() {
        let message = warning(&scan("PESEL 44051401359"));
        assert!(message.contains("data: PESEL number. It was sent."));
        assert!(!message.contains("Rotate"));
    }

    #[test]
    fn lists_equal_descriptions_once() {
        let text = format!("{} {}", github_token('a'), github_token('b'));
        let message = warning(&scan(&text));
        assert_eq!(message.matches("GitHub token").count(), 1);
        assert!(message.contains("Rotate the credentials"));
    }

    #[test]
    fn says_that_a_value_was_not_hidden() {
        let message = exposure(&scan(&github_token('a')));
        assert!(message.contains("GitHub token (ghp_••••)"));
        assert!(message.contains("NOT hidden"));
        let mut alert = sample("a");
        alert.action = Action::Exposed;
        assert!(notification_title(&alert).contains("NOT hidden"));
        alert.findings.clear();
        assert!(notification_title(&alert).contains("not checked"));
        assert_eq!(notification_body(&alert), "Too large to check in shop");
    }

    #[test]
    fn shortens_long_lists() {
        let items = ["a", "b", "c", "d", "e"].map(str::to_owned);
        assert_eq!(join_unique(items.into_iter()), "a, b, c and 2 more");
    }

    #[test]
    fn notification_never_shows_the_preview() {
        let mut alert = sample("a");
        alert.findings = scan(&github_token('a'));
        assert_eq!(notification_body(&alert), "GitHub token in shop");
        alert.project.clear();
        assert_eq!(notification_body(&alert), "GitHub token");
    }
}
