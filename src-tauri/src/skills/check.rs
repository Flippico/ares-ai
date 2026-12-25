use std::path::Path;

use super::problem::{Problem, UNCHECKED, problem};
use super::resolve::{Resolved, resolve};
use super::{Ratings, approvals, findings_of, record};
use crate::config;
use crate::policy::Places;

/// What to do with a call, from the least to the most strict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Warn,
    Ask,
    Block,
}

/// Why a skill should not simply run. For the reason, see [`Problem`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub level: Level,
    pub reason: &'static str,
}

/// Checks a skill at the moment it starts. Says nothing about one that may run.
pub fn check(places: &Places, cwd: &Path, name: &str, is_typed: bool) -> Option<Verdict> {
    let stored = config::load(&places.data);
    let is_damaged = stored.is_err();
    let config = stored.unwrap_or_default();
    if !config.skill_checks {
        return None;
    }
    let Problem {
        reason,
        is_critical,
    } = match resolve(places, cwd, name) {
        Resolved::BuiltIn => return None,
        Resolved::Several | Resolved::Unknown => Problem {
            reason: UNCHECKED,
            is_critical: false,
        },
        Resolved::One(skill) => {
            let known = record::load(&places.data, &skill.id);
            let record = record::read(&skill, &known);
            let findings = findings_of(&record, &Ratings::new());
            let approvals = approvals::load(&places.data).unwrap_or_default();
            problem(approvals.get(&skill.id), &record, &findings)?
        }
    };
    let has_started = config.skills_opened || is_damaged || approvals::exist(&places.data);
    let level = match reason {
        _ if is_critical => Level::Block,
        _ if !has_started => return None,
        _ if config.skill_block => Level::Block,
        UNCHECKED => Level::Warn,
        _ if is_typed => Level::Warn,
        _ => Level::Ask,
    };
    Some(Verdict { level, reason })
}
