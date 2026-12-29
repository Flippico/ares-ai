use std::path::Path;

use super::problem::{Problem, UNCHECKED, problem};
use super::resolve::{Resolved, resolve};
use super::{approvals, findings_of, is_trusted, ratings, record};
use crate::apps::AppId;
use crate::config::{self, Config};
use crate::policy::Places;

/// What to do with a call, from the least to the most strict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Warn,
    Ask,
    Block,
}

/// A skill that is about to start.
pub struct Start<'s> {
    pub app: AppId,
    pub cwd: &'s Path,
    pub name: &'s str,
    /// Says which one, when an app knows several with this name.
    pub path: Option<&'s Path>,
    pub is_typed: bool,
}

/// Why a skill should not simply run. For the reason, see [`Problem`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub level: Level,
    pub reason: &'static str,
}

/// Until the user has seen the list or approved a skill, only critical findings count.
pub fn is_quiet(config: &Config, places: &Places) -> bool {
    !config.skills_opened && !approvals::exist(&places.data)
}

/// Checks a skill at the moment it starts. Says nothing about one that may run.
pub fn check(places: &Places, start: &Start) -> Option<Verdict> {
    let stored = config::load(&places.data);
    let is_damaged = stored.is_err();
    let config = stored.unwrap_or_default();
    if !config.skill_checks {
        return None;
    }
    let mut is_safe = false;
    let Problem {
        reason,
        is_critical,
    } = match resolve(places, start) {
        Resolved::BuiltIn => return None,
        Resolved::Several | Resolved::Unknown => Problem {
            reason: UNCHECKED,
            is_critical: false,
        },
        Resolved::One(skill) => {
            let known = record::load(&places.data, &skill.id);
            let record = record::read(&skill, &known);
            let ratings = ratings::load(&places.data);
            let findings = findings_of(&record, &ratings);
            is_safe = is_trusted(&record, &ratings);
            let approvals = approvals::load(&places.data).unwrap_or_default();
            problem(approvals.get(&skill.id), &record, &findings)?
        }
    };
    let level = match reason {
        _ if is_critical => Level::Block,
        _ if !is_damaged && is_quiet(&config, places) => return None,
        _ if config.skill_block => Level::Block,
        _ if is_safe => return None,
        UNCHECKED => Level::Warn,
        _ if start.is_typed => Level::Warn,
        _ => Level::Ask,
    };
    Some(Verdict { level, reason })
}
