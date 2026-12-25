use std::cmp::Reverse;
use std::mem;

use crate::command::{Commands, Program};
use crate::path;
use crate::target::{Choice, Rule, Target, TargetKind};

const SHELL_TOOL: &str = "Bash";
const SKILL_TOOL: &str = "Skill";

/// A rule that is ready to be compared.
#[derive(Debug, Clone)]
pub struct Active {
    pub rule: Rule,
    /// For a path rule: the folder, and the place that its links lead to.
    pub folders: Vec<String>,
    pub writes_only: bool,
}

#[derive(Debug, Default)]
pub struct Rules {
    list: Vec<Active>,
}

/// Why a call is asked about or blocked. It never says that a call is allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub choice: Choice,
    pub target: Target,
    /// The command could not be read, so its strictest rule applies.
    pub unclear: bool,
}

impl Rules {
    pub fn new(list: Vec<Active>) -> Self {
        Self { list }
    }

    pub fn tool(&self, name: &str) -> Option<Decision> {
        decide(self.named(TargetKind::Tool, name))
    }

    /// A skill that Claude starts, by all its names. The strictest rule for any of them applies.
    /// For one that the user types, see [`Rules::typed_skill`].
    pub fn skill(&self, names: &[impl AsRef<str>]) -> Option<Decision> {
        let tool = || self.named(TargetKind::Tool, SKILL_TOOL);
        decide(self.skill_rule(names).or_else(tool))
    }

    pub fn typed_skill(&self, names: &[impl AsRef<str>]) -> Option<Decision> {
        decide(self.skill_rule(names))
    }

    fn skill_rule(&self, names: &[impl AsRef<str>]) -> Option<&Rule> {
        let names = names.iter();
        strictest(names.filter_map(|name| self.named(TargetKind::Skill, name.as_ref())))
    }

    /// One tool, then its service, then the rule for new services. `is_new` is only called when
    /// the tool and the service have no rule.
    pub fn service(
        &self,
        tool: &str,
        server: &str,
        is_new: impl FnOnce() -> bool,
    ) -> Option<Decision> {
        let service = || self.named(TargetKind::Server, server);
        let new_server = || {
            let rule = self.named(TargetKind::NewServer, "")?;
            (rule.choice > Choice::Allow && is_new()).then_some(rule)
        };
        let rule = self.named(TargetKind::Tool, tool);
        decide(rule.or_else(service).or_else(new_server))
    }

    /// `paths` are spellings of what the call touches. The strictest result applies, also between
    /// a folder and the tool, so that a protected folder never loosens a blocked tool.
    pub fn files(&self, tool: &str, paths: &[String], writes: bool) -> Option<Decision> {
        let folders = paths.iter().filter_map(|path| self.folder(path, writes));
        let tool = self.named(TargetKind::Tool, tool);
        decide(strictest(folders.chain(tool)))
    }

    /// For each program: the program with its arguments, the program, then all commands. The
    /// strictest result of any program applies.
    pub fn command(&self, tool: &str, commands: &Commands) -> Option<Decision> {
        let shell = || self.named(TargetKind::Tool, SHELL_TOOL);
        let any = self.named(TargetKind::Tool, tool).or_else(shell);
        let programs = commands.programs.iter();
        let programs = programs.filter_map(|program| self.program(program).or(any));
        let unnamed = any.filter(|_| commands.unclear || commands.programs.is_empty());
        let read = decide(strictest(programs.chain(unnamed)));
        if !commands.unclear {
            return read;
        }
        let strict = decide(strictest(self.of_kind(TargetKind::Command)));
        let read_choice = read.as_ref().map(|decision| decision.choice);
        match strict {
            Some(strict) if Some(strict.choice) > read_choice => Some(Decision {
                unclear: true,
                ..strict
            }),
            _ => read,
        }
    }

    fn of_kind(&self, kind: TargetKind) -> impl Iterator<Item = &Rule> {
        let rules = self.list.iter().map(|active| &active.rule);
        rules.filter(move |rule| rule.target.kind == kind)
    }

    fn named(&self, kind: TargetKind, name: &str) -> Option<&Rule> {
        let target = Target::new(kind, name);
        let rules = self.of_kind(kind);
        strictest(rules.filter(|rule| rule.target.is_same(&target)))
    }

    /// The closest folder decides. A file name that is protected everywhere is not narrower or
    /// wider than a folder, so the stricter of the two applies, unless a rule names this file.
    fn folder(&self, path: &str, writes: bool) -> Option<&Rule> {
        let rules = self.list.iter().filter(|active| {
            let mut folders = active.folders.iter();
            (writes || !active.writes_only) && folders.any(|folder| path::is_inside(path, folder))
        });
        let (everywhere, folders): (Vec<&Active>, Vec<&Active>) =
            rules.partition(|active| active.folders.iter().any(|f| path::is_everywhere(f)));
        let closest = folders.into_iter().min_by_key(|active| {
            let depth = active.folders.first().map_or(0, |folder| depth(folder));
            Reverse((depth, active.rule.choice))
        });
        let names_file = closest.is_some_and(|active| {
            let mut folders = active.folders.iter();
            folders.any(|folder| path::is_inside(folder, path))
        });
        let everywhere = everywhere.into_iter().filter(|_| !names_file);
        strictest(closest.into_iter().chain(everywhere).map(|a| &a.rule))
    }

    fn program(&self, program: &Program) -> Option<&Rule> {
        let rules = self.of_kind(TargetKind::Command);
        let matching = rules.filter(|rule| runs(program, &rule.target.name));
        matching.min_by_key(|rule| {
            let words = rule.target.name.split(' ').count();
            Reverse((words, rule.choice))
        })
    }
}

fn decide(rule: Option<&Rule>) -> Option<Decision> {
    let rule = rule.filter(|rule| rule.choice > Choice::Allow)?;
    Some(Decision {
        choice: rule.choice,
        target: rule.target.clone(),
        unclear: false,
    })
}

/// Returns the first of the strictest rules.
fn strictest<'r>(rules: impl Iterator<Item = &'r Rule>) -> Option<&'r Rule> {
    rules.min_by_key(|rule| Reverse(rule.choice))
}

fn depth(folder: &str) -> usize {
    folder.split('/').filter(|part| !part.is_empty()).count()
}

fn runs(program: &Program, rule: &str) -> bool {
    let mut words = rule.split(' ');
    let is_program = words
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(&program.name));
    is_program && has_words(&program.args, words)
}

/// Looks for the words of a rule such as `git push` after any options, as in `git -C dir push`.
fn has_words<'r>(args: &[Option<String>], mut words: impl Iterator<Item = &'r str>) -> bool {
    let Some(mut word) = words.next() else {
        return true;
    };
    let mut after_option = false;
    for arg in args {
        let may_be_value = mem::take(&mut after_option);
        match arg.as_deref() {
            Some(text) if text != word && text.starts_with('-') => {
                after_option = !text.contains('=');
            }
            Some(text) if text != word && may_be_value => {}
            Some(text) if text != word => return false,
            None if may_be_value => {}
            _ => match words.next() {
                Some(next) => word = next,
                None => return true,
            },
        }
    }
    false
}
