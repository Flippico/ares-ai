use std::cmp::{Ordering, Reverse};
use std::path::{Path, PathBuf};

use ares_license::{Feature, Permit};
use ares_policy::{Choice, Commands, Decision, Target, TargetKind};
use serde_json::{Value, json};

use super::call::{Call, Subject, shorter_services, without_secrets};
use super::report::Reporter;
use crate::alerts::Action;
use crate::apps::AppId;
use crate::policy::{self, Places};
use crate::skills::{Level, Start};
use crate::usage::{self, Use};
use crate::{config, events, notice, paths, skills};

/// What the first use of a connected service means where an app can't ask: `Block` or `Allow`.
const NEW_SERVICE_WITHOUT_QUESTION: Choice = Choice::Block;

/// What Ares AI says about a call, and how strict it is.
struct Answer {
    level: Level,
    text: String,
    /// The rule or the finding that a question is about.
    decision: Option<Decision>,
    skill_reason: Option<&'static str>,
}

impl Answer {
    fn new(level: Level, text: String) -> Self {
        Self {
            level,
            text,
            decision: None,
            skill_reason: None,
        }
    }
}

/// Applies the rules to a tool call, and checks a skill. Without a reason it says nothing, so
/// that the app's own permissions decide. No feature of the license stands for the rules, so they
/// apply whenever Ares AI may run.
pub fn check(call: &Call, places: &Places, permit: &Permit) -> Option<Value> {
    let skill = match call.subject() {
        Subject::Skill(name) if permit.allows(Feature::SkillScanner) => {
            check_skill(call, places, name, false)
        }
        _ => None,
    };
    let answer = strictest(answer_from_rules(call, places), skill)?;
    let choice = match answer.level {
        Level::Warn => return Some(json!({ "systemMessage": answer.text })),
        Level::Ask => {
            let mut reporter = Reporter::new(&places.data, call);
            reporter.report_asked(answer.decision.as_ref(), answer.skill_reason);
            reporter.finish();
            "ask"
        }
        Level::Block => "deny",
    };
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": events::BEFORE_TOOL,
            "permissionDecision": choice,
            "permissionDecisionReason": answer.text
        }
    }))
}

/// Claude Code cannot ask about a skill that the user types, so asking becomes a warning.
pub fn check_typed_skill(call: &Call, places: &Places, permit: &Permit) -> Option<Value> {
    let name = call.typed_skill()?;
    let is_checked = !call.is_built_in() && permit.allows(Feature::SkillScanner);
    let skill = match is_checked {
        true => check_skill(call, places, name, true),
        false => None,
    };
    let answer = strictest(answer_for_typed(call, places, name), skill);
    let is_blocked = answer.as_ref().is_some_and(|a| a.level == Level::Block);
    if !is_blocked && is_enabled(&places.data) {
        save(&places.data, vec![used(call, TargetKind::Skill, name)]);
    }
    let text = answer?.text;
    Some(match is_blocked {
        true => json!({ "decision": "block", "reason": text }),
        false => json!({ "systemMessage": text }),
    })
}

/// Of two equally strict answers, both texts are shown.
fn strictest(rule: Option<Answer>, skill: Option<Answer>) -> Option<Answer> {
    let (rule, skill) = match (rule, skill) {
        (Some(rule), Some(skill)) => (rule, skill),
        (rule, skill) => return rule.or(skill),
    };
    match rule.level.cmp(&skill.level) {
        Ordering::Greater => Some(rule),
        Ordering::Less => Some(skill),
        Ordering::Equal => Some(Answer {
            level: rule.level,
            text: format!("{} {}", rule.text, skill.text),
            decision: rule.decision,
            skill_reason: skill.skill_reason,
        }),
    }
}

fn answer_from_rules(call: &Call, places: &Places) -> Option<Answer> {
    let decision = decide(call, places)?;
    let service = match call.subject() {
        Subject::Service(server, _) => server.to_owned(),
        _ => String::new(),
    };
    let subject = notice::subject(&decision, &clean(&service), &clean(&decision.target.name));
    if !call.app.can_ask() && decision.choice == Choice::Ask {
        let is_new_service = decision.target.kind == TargetKind::NewServer;
        if is_new_service && NEW_SERVICE_WITHOUT_QUESTION == Choice::Allow {
            return None;
        }
    }
    let blocked = |text: String| denied(call, &places.data, &decision, text);
    Some(match decision.choice {
        Choice::Block => blocked(notice::denial(&subject)),
        _ if !call.app.can_ask() => blocked(notice::cannot_ask(&subject, call.app)),
        _ => Answer {
            decision: Some(decision),
            ..Answer::new(Level::Ask, notice::question(&subject, call.app))
        },
    })
}

fn answer_for_typed(call: &Call, places: &Places, name: &str) -> Option<Answer> {
    if !is_enabled(&places.data) {
        return None;
    }
    let names = skills::names(places, &start(call, name, true));
    let decision = policy::active(places).typed_skill(&names)?;
    let subject = notice::subject(&decision, "", &clean(name));
    Some(match decision.choice {
        Choice::Block => denied(call, &places.data, &decision, notice::denial(&subject)),
        _ => Answer::new(Level::Warn, notice::reminder(&subject)),
    })
}

fn denied(call: &Call, dir: &Path, decision: &Decision, text: String) -> Answer {
    let mut reporter = Reporter::new(dir, call);
    reporter.report_denied(decision);
    reporter.finish();
    Answer::new(Level::Block, text)
}

fn start<'c>(call: &'c Call, name: &'c str, is_typed: bool) -> Start<'c> {
    Start {
        app: call.app,
        cwd: call.cwd(),
        name,
        path: call.skill_path(),
        is_typed,
    }
}

/// Compares the skill on disk with what the user approved.
fn check_skill(call: &Call, places: &Places, name: &str, is_typed: bool) -> Option<Answer> {
    let verdict = skills::check(places, &start(call, name, is_typed))?;
    let level = match verdict.level {
        Level::Ask if !call.app.can_ask() => Level::Block,
        level => level,
    };
    // A question is reported when it is asked, together with that of a rule.
    let action = match level {
        Level::Block => Some(Action::SkillBlocked),
        Level::Warn => Some(Action::SkillWarned),
        Level::Ask => None,
    };
    if let Some(action) = action {
        let mut reporter = Reporter::new(&places.data, call);
        reporter.report_skill(action, verdict.reason);
        reporter.finish();
    }
    Some(Answer {
        skill_reason: Some(verdict.reason),
        ..Answer::new(level, notice::skill(&clean(name), verdict.reason, level))
    })
}

/// Remembers what a call used, once it has run.
pub fn record(call: &Call, dir: &Path) {
    if !is_enabled(dir) {
        return;
    }
    let mut uses = vec![used(call, TargetKind::Tool, call.tool())];
    match call.subject() {
        Subject::Skill(name) => uses.push(used(call, TargetKind::Skill, name)),
        Subject::Shell(command) if !call.is_typed_input => {
            let programs = Commands::read(command).programs.into_iter();
            uses.extend(programs.map(|program| used(call, TargetKind::Command, &program.name)));
        }
        Subject::Service(server, origin) => uses.push(service(call, server, origin)),
        Subject::Shell(_) | Subject::Reads(_) | Subject::Writes(_) | Subject::Other => {}
    }
    save(dir, uses);
}

fn decide(call: &Call, places: &Places) -> Option<Decision> {
    if !is_enabled(&places.data) {
        return None;
    }
    let rules = policy::active(places);
    let tool = call.tool();
    let files = |paths: &[PathBuf], writes: bool| {
        let paths = paths.iter().map(|path| path.to_string_lossy());
        let spellings = paths.flat_map(|path| paths::spellings(&places.expand(&path)));
        rules.files(tool, &spellings.collect::<Vec<_>>(), writes)
    };
    match call.subject() {
        Subject::Skill(name) => rules.skill(&skills::names(places, &start(call, name, false))),
        Subject::Shell(command) => {
            let mut commands = Commands::read(command);
            commands.unclear |= tool == "PowerShell";
            rules.command(tool, &commands)
        }
        Subject::Reads(paths) => files(&paths, false),
        Subject::Writes(paths) => {
            // A patch does the work of two tools of Claude Code, so their rules cover it too.
            let same: &[&str] = match tool {
                "apply_patch" => &["Edit", "Write"],
                _ => &[],
            };
            let others = same.iter().filter_map(|tool| rules.tool(tool));
            let all = files(&paths, true).into_iter().chain(others);
            all.min_by_key(|decision| Reverse(decision.choice))
        }
        Subject::Service(server, origin) => {
            let is_new = || !usage::is_known(&places.data, &service(call, server, origin));
            let found = rules.service(tool, server, is_new);
            if call.app != AppId::Copilot {
                return found;
            }
            let others = shorter_services(server);
            let others = others.filter_map(|server| rules.service("", server, || false));
            let all = found.into_iter().chain(others);
            all.min_by_key(|decision| Reverse(decision.choice))
        }
        Subject::Other => {
            // The name that the app has for it, under which a user may have made a rule.
            let own = match (call.app, tool) {
                (AppId::Opencode, "Agent") => Some("subagent"),
                (AppId::Gemini, "WebFetch") => Some("web_fetch"),
                _ => None,
            };
            let own = own.and_then(|own| rules.tool(own));
            let all = rules.tool(tool).into_iter().chain(own);
            all.min_by_key(|decision| Reverse(decision.choice))
        }
    }
}

fn is_enabled(dir: &Path) -> bool {
    config::load(dir).unwrap_or_default().policy
}

fn used(call: &Call, kind: TargetKind, name: &str) -> Use {
    Use {
        app: call.app,
        target: Target::new(kind, name),
        origin: String::new(),
    }
}

fn service(call: &Call, name: &str, origin: &str) -> Use {
    Use {
        origin: origin.to_owned(),
        ..used(call, TargetKind::Server, name)
    }
}

/// Leaves out names that no rule could have, and names with a secret in them.
fn save(dir: &Path, uses: Vec<Use>) {
    let mut kept: Vec<Use> = Vec::new();
    for used in uses {
        let name = &used.target.name;
        let is_valid = used.target.check().is_ok() && without_secrets(name) == *name;
        if is_valid && !kept.contains(&used) {
            kept.push(used);
        }
    }
    if !kept.is_empty() {
        let _ = usage::record(dir, kept);
    }
}

fn clean(name: &str) -> String {
    notice::clean(&without_secrets(name))
}
