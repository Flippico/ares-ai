use std::path::Path;

use ares_detect::Finding;
use ares_policy::{Decision, TargetKind};

use super::call::{Call, without_secrets};
use super::marker;
use super::masking::Secret;
use crate::alerts::{self, Action, Message, SECRET, Source, SourceKind};
use crate::notice;
use crate::real;
use crate::sessions::Session;

/// Names masks and records alerts for one hook call. It works without a session file too: the
/// masks are then not numbered, and an alert can be repeated.
pub struct Reporter<'c> {
    dir: &'c Path,
    call: &'c Call,
    source: Source,
    session: Option<Session>,
}

impl<'c> Reporter<'c> {
    pub fn new(dir: &'c Path, call: &'c Call) -> Self {
        let id = call.session_id.as_deref().unwrap_or_default();
        Self {
            dir,
            call,
            source: call.source(),
            session: Session::open(dir, id).ok(),
        }
    }

    pub fn mask(&mut self, secret: &Secret) -> String {
        let kind = secret.finding.kind;
        let session = self.session.as_mut();
        let (kind, number) = session.map_or((kind, 0), |s| s.mask(kind, &secret.value));
        marker::format(kind, number)
    }

    /// Records one alert, and returns the findings that this session has not reported yet.
    pub fn report(&mut self, action: Action, secrets: &[&Secret]) -> Vec<Finding> {
        let mut fresh = Vec::new();
        let mut placeholders = Vec::new();
        let mut prints = Vec::new();
        // After the history was cleared, a value that is replaced again is recorded again.
        let cleared = match action {
            Action::Masked => alerts::cleared_at(self.dir),
            _ => None,
        };
        for secret in secrets {
            let is_new = match cleared {
                Some(at) => self.is_new(action, &format!("{at} {}", secret.value)),
                None => self.is_new(action, &secret.value),
            };
            if is_new {
                fresh.push(secret.finding.clone());
                if action == Action::Masked {
                    placeholders.push(self.mask(secret));
                } else if secret.finding.kind.is_public() && prints.len() < real::MAX_PRINTS {
                    prints.extend(real::print(&secret.value));
                }
            }
        }
        if !fresh.is_empty() {
            let mut alert = self.call.alert(self.source.clone(), action, fresh.clone());
            alert.placeholders = placeholders;
            alert.prints = prints;
            let _ = alerts::append(self.dir, &alert);
        }
        fresh
    }

    /// Returns false when this session has already reported it for the same source.
    pub fn report_unchecked(&mut self) -> bool {
        let is_new = self.is_new(Action::Exposed, "");
        if is_new {
            self.record(Action::Exposed, Vec::new());
        }
        is_new
    }

    /// Records the first time in a session that a rule blocks a call.
    pub fn report_denied(&mut self, decision: &Decision) {
        let target = &decision.target;
        let rule = format!("{:?} {}", target.kind, target.name);
        let session = self.session.as_mut();
        let any_source = Source::default();
        if session.is_none_or(|s| s.is_first_alert(&any_source, Action::Denied, &rule)) {
            self.name_program(decision);
            self.record(Action::Denied, Vec::new());
        }
    }

    /// Records every question, because each one stops the agent until the user answers.
    pub fn report_asked(&mut self, decision: Option<&Decision>, skill_reason: Option<&str>) {
        if let Some(decision) = decision {
            self.name_program(decision);
        }
        let mut alert = self
            .call
            .alert(self.source.clone(), Action::Asked, Vec::new());
        alert.skill_reason = skill_reason.map(str::to_owned);
        let _ = alerts::append(self.dir, &alert);
    }

    /// Of a longer command, the program that the rule is about.
    fn name_program(&mut self, decision: &Decision) {
        let target = &decision.target;
        if target.kind == TargetKind::Command && !decision.unclear {
            self.source = Source {
                kind: SourceKind::Command,
                name: target.name.clone(),
            };
        }
    }

    /// Records the first time in a session that a skill was stopped for this reason.
    pub fn report_skill(&mut self, action: Action, reason: &str) {
        if self.is_new(action, reason) {
            let mut alert = self.call.alert(self.source.clone(), action, Vec::new());
            alert.skill_reason = Some(reason.to_owned());
            let _ = alerts::append(self.dir, &alert);
        }
    }

    /// Records the first time in a session that this text is stopped or let through. What needs
    /// the user is recorded once until it is done, whatever the text. The session keeps a keyed
    /// hash of the text, and the alert nothing of it.
    pub fn report_message(
        &mut self,
        action: Action,
        message: Message,
        findings: Vec<Finding>,
        text: &str,
    ) {
        self.source = Source {
            kind: SourceKind::Message,
            name: notice::clean(&without_secrets(self.call.tool())),
        };
        let to = message.to.as_deref().unwrap_or_default();
        let is_secret = message.reason == SECRET;
        let value = format!("{} {to} {text}", message.reason);
        let mut alert = self.call.alert(self.source.clone(), action, findings);
        alert.message = Some(message);
        // A question stops the agent each time, also about the same text.
        let is_new = match alert.needs_user() {
            _ if alert.is_question() => true,
            // Each credential has to be replaced, so each one counts, but only once.
            true if is_secret => self.is_new(action, &credentials(text)),
            true => !alerts::is_open_already(self.dir, &alert),
            false => self.is_new(action, &value),
        };
        if is_new {
            let _ = alerts::append(self.dir, &alert);
        }
    }

    /// Records the first message in a session that could not be read.
    pub fn report_unreadable(&mut self, message: Message) {
        let session = self.session.as_mut();
        let is_new =
            |s: &mut Session| s.is_first_alert(&Source::default(), Action::Warned, &message.reason);
        if session.is_none_or(is_new) {
            self.report_message(Action::Warned, message, Vec::new(), "");
        }
    }

    pub fn finish(self) {
        if let Some(session) = self.session {
            let _ = session.save();
        }
    }

    fn is_new(&mut self, action: Action, value: &str) -> bool {
        let session = self.session.as_mut();
        session.is_none_or(|s| s.is_first_alert(&self.source, action, value))
    }

    fn record(&self, action: Action, findings: Vec<Finding>) {
        let alert = self.call.alert(self.source.clone(), action, findings);
        let _ = alerts::append(self.dir, &alert);
    }
}

fn credentials(text: &str) -> String {
    let locations = ares_detect::locate(text).into_iter();
    let locations = locations.filter(|location| location.kind.is_credential());
    let mut values: Vec<&str> = locations.map(|location| location.value(text)).collect();
    values.sort_unstable();
    values.dedup();
    values.join("\n")
}
