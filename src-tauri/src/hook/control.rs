use std::path::{Path, PathBuf};

use ares_policy::{Choice, Commands, Decision, Target, TargetKind};
use serde_json::{Value, json};

use super::call::{Call, Subject, without_secrets};
use super::report::Reporter;
use crate::policy::{self, Places};
use crate::usage::{self, Use};
use crate::{config, events, notice, paths};

/// Applies the rules to a tool call. Without a rule it says nothing, so that Claude Code's own
/// permissions decide.
pub fn check(call: &Call, dir: &Path) -> Option<Value> {
    let decision = decide(call, dir)?;
    let service = match call.subject() {
        Subject::Service(server, _) => server.to_owned(),
        _ => String::new(),
    };
    let subject = notice::subject(&decision, &clean(&service), &clean(&decision.target.name));
    let (choice, reason) = match decision.choice {
        Choice::Block => {
            deny(call, dir, &decision);
            ("deny", notice::denial(&subject))
        }
        _ => ("ask", notice::question(&subject)),
    };
    Some(json!({
        "hookSpecificOutput": {
            "hookEventName": events::BEFORE_TOOL,
            "permissionDecision": choice,
            "permissionDecisionReason": reason
        }
    }))
}

/// Claude Code cannot ask about a skill that the user types, so asking becomes a warning.
pub fn check_typed_skill(call: &Call, dir: &Path) -> Option<Value> {
    let name = call.typed_skill()?;
    if !is_enabled(dir) {
        return None;
    }
    let decision = policy::active(&Places::current(dir)?).typed_skill(name);
    let choice = decision.as_ref().map(|decision| decision.choice);
    if choice != Some(Choice::Block) {
        save(dir, vec![used(TargetKind::Skill, name)]);
    }
    let decision = decision?;
    let subject = notice::subject(&decision, "", &clean(name));
    if decision.choice == Choice::Block {
        deny(call, dir, &decision);
        return Some(json!({ "decision": "block", "reason": notice::denial(&subject) }));
    }
    Some(json!({ "systemMessage": notice::reminder(&subject) }))
}

/// Remembers what a call used, once it has run.
pub fn record(call: &Call, dir: &Path) {
    if !is_enabled(dir) {
        return;
    }
    let mut uses = vec![used(TargetKind::Tool, call.tool())];
    match call.subject() {
        Subject::Skill(name) => uses.push(used(TargetKind::Skill, name)),
        Subject::Shell(command) => {
            let programs = Commands::read(command).programs.into_iter();
            uses.extend(programs.map(|program| used(TargetKind::Command, &program.name)));
        }
        Subject::Service(server, origin) => uses.push(service(server, origin)),
        Subject::Reads(_) | Subject::Writes(_) | Subject::Other => {}
    }
    save(dir, uses);
}

fn decide(call: &Call, dir: &Path) -> Option<Decision> {
    if !is_enabled(dir) {
        return None;
    }
    let places = Places::current(dir)?;
    let rules = policy::active(&places);
    let tool = call.tool();
    let files = |paths: &[PathBuf], writes: bool| {
        let paths = paths.iter().map(|path| path.to_string_lossy());
        let spellings = paths.flat_map(|path| paths::spellings(&places.expand(&path)));
        rules.files(tool, &spellings.collect::<Vec<_>>(), writes)
    };
    match call.subject() {
        Subject::Skill(name) => rules.skill(name),
        Subject::Shell(command) => {
            let mut commands = Commands::read(command);
            commands.unclear |= tool == "PowerShell";
            rules.command(tool, &commands)
        }
        Subject::Reads(paths) => files(&paths, false),
        Subject::Writes(paths) => files(&paths, true),
        Subject::Service(server, origin) => {
            let is_new = || !usage::is_known(dir, &service(server, origin));
            rules.service(tool, server, is_new)
        }
        Subject::Other => rules.tool(tool),
    }
}

fn is_enabled(dir: &Path) -> bool {
    config::load(dir).unwrap_or_default().policy
}

fn deny(call: &Call, dir: &Path, decision: &Decision) {
    let mut reporter = Reporter::new(dir, call);
    reporter.report_denied(decision);
    reporter.finish();
}

fn used(kind: TargetKind, name: &str) -> Use {
    Use {
        target: Target::new(kind, name),
        origin: String::new(),
    }
}

fn service(name: &str, origin: &str) -> Use {
    Use {
        origin: origin.to_owned(),
        ..used(TargetKind::Server, name)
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
