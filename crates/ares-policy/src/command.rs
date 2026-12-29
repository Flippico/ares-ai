use std::slice;

use crate::shell::{self, Word};

const MAX_DEPTH: usize = 8;
const MAX_PROGRAMS: usize = 256;
const MAX_ARGS: usize = 64;
const SHELLS: [&str; 8] = ["sh", "bash", "zsh", "dash", "ksh", "fish", "csh", "tcsh"];
const FIND_ACTIONS: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];

/// The programs that a command runs.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Commands {
    pub programs: Vec<Program>,
    /// The command can run something that is not in the list.
    pub unclear: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Without its folder, in lower case.
    pub name: String,
    /// `None` for an argument that is only known when the command runs.
    pub(crate) args: Vec<Option<String>>,
}

/// A program that runs the command in its arguments.
struct Wrapper {
    name: &'static str,
    /// Options without a value.
    flags: &'static str,
    /// Options with a value.
    valued: &'static str,
    /// Arguments before the command.
    operands: usize,
}

const fn wrapper(
    name: &'static str,
    flags: &'static str,
    valued: &'static str,
    operands: usize,
) -> Wrapper {
    Wrapper {
        name,
        flags,
        valued,
        operands,
    }
}

static WRAPPERS: [Wrapper; 25] = [
    wrapper("arch", "", "", 0),
    wrapper("builtin", "", "", 0),
    wrapper("busybox", "", "", 0),
    wrapper("caffeinate", "dimsu", "tw", 0),
    wrapper("command", "p", "", 0),
    wrapper("doas", "Lns", "aCu", 0),
    wrapper("env", "0iv", "CPu", 0),
    wrapper("exec", "cl", "a", 0),
    wrapper("flock", "enosux", "Ew", 1),
    wrapper("gtimeout", "v", "ks", 1),
    wrapper("ionice", "t", "cn", 0),
    wrapper("nice", "0123456789", "n", 0),
    wrapper("nocorrect", "", "", 0),
    wrapper("noglob", "", "", 0),
    wrapper("nohup", "", "", 0),
    wrapper("script", "adeFkpqr", "tT", 1),
    wrapper("setsid", "cfw", "", 0),
    wrapper("stdbuf", "", "eio", 0),
    wrapper("sudo", "ABbEeHiKklNnPSsVv", "aCcDghpRrTtUu", 0),
    wrapper("time", "ahlpvV", "fo", 0),
    wrapper("timeout", "v", "ks", 1),
    wrapper("toybox", "", "", 0),
    wrapper("unbuffer", "p", "", 0),
    wrapper("watch", "bcdegtwx", "nq", 0),
    wrapper("xargs", "0oprtx", "aDdEIJLnPRSs", 0),
];

impl Commands {
    /// Splits joined commands, and looks into substitutions, wrappers and `sh -c`.
    pub fn read(text: &str) -> Self {
        let mut commands = Self::default();
        commands.script(text, 0);
        commands
    }

    fn script(&mut self, text: &str, depth: usize) {
        if depth > MAX_DEPTH {
            self.unclear = true;
            return;
        }
        let script = shell::read(text);
        self.unclear |= script.unclear;
        for line in &script.lines {
            self.line(line, depth);
        }
    }

    fn line(&mut self, words: &[Word], depth: usize) {
        let mut words = shell::without_prefix(words);
        while let Some((first, args)) = words.split_first() {
            let Some(name) = first.program() else {
                self.unclear = true;
                return;
            };
            let name = name.to_lowercase();
            words = shell::without_prefix(self.inner(&name, args, depth));
            self.add(name, args);
        }
    }

    fn add(&mut self, name: String, args: &[Word]) {
        if self.programs.len() >= MAX_PROGRAMS {
            self.unclear = true;
            return;
        }
        let args = args.iter().take(MAX_ARGS);
        let args = args.map(|word| (!word.is_open()).then(|| word.text.clone()));
        self.programs.push(Program {
            name,
            args: args.collect(),
        });
    }

    /// Returns the command that a wrapper runs, or reads what a program runs in another way.
    fn inner<'w>(&mut self, name: &str, args: &'w [Word], depth: usize) -> &'w [Word] {
        match name {
            "eval" => self.text(args, depth),
            "trap" => self.text(args.get(..1).unwrap_or_default(), depth),
            "find" | "gfind" => self.find(args, depth),
            "parallel" => self.unclear = true,
            _ if SHELLS.contains(&name) => self.shell(args, depth),
            _ => {
                let mut wrappers = WRAPPERS.iter();
                if let Some(wrapper) = wrappers.find(|wrapper| wrapper.name == name) {
                    return self.behind(wrapper, args, depth);
                }
            }
        }
        &[]
    }

    fn text(&mut self, words: &[Word], depth: usize) {
        self.unclear |= words.iter().any(Word::is_open);
        let texts: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
        self.script(&texts.join(" "), depth + 1);
    }

    fn find(&mut self, args: &[Word], depth: usize) {
        if depth >= MAX_DEPTH {
            self.unclear = true;
            return;
        }
        let mut rest = args;
        while let Some((first, action)) = rest.split_first() {
            rest = action;
            if FIND_ACTIONS.contains(&first.text.as_str()) {
                let mut words = action.iter();
                let end = words.position(|word| matches!(word.text.as_str(), ";" | "+"));
                let (own, after) = action.split_at(end.unwrap_or(action.len()));
                self.line(own, depth + 1);
                // The words of this action belong to its program, so none is read twice.
                rest = after;
            }
        }
    }

    /// Without `-c` or a file, a shell runs whatever arrives on its input.
    fn shell(&mut self, args: &[Word], depth: usize) {
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg.is_open() {
                break;
            }
            let Some(options) = arg.text.strip_prefix(['-', '+']) else {
                return;
            };
            if options.starts_with('-') {
                continue;
            }
            if options.contains('c') {
                let script = args.find(|arg| !arg.text.starts_with('-'));
                match script {
                    Some(script) => self.text(slice::from_ref(script), depth),
                    None => self.unclear = true,
                }
                return;
            }
            if options.is_empty() || options.contains('s') {
                break;
            }
            if options.ends_with(['o', 'O']) {
                args.next();
            }
        }
        self.unclear = true;
    }

    fn behind<'w>(&mut self, wrapper: &Wrapper, args: &'w [Word], depth: usize) -> &'w [Word] {
        let mut rest = args;
        while let Some((first, after)) = rest.split_first() {
            let Some(option) = first.text.strip_prefix('-') else {
                break;
            };
            if wrapper.name == "command" && option.starts_with(['v', 'V']) {
                return &[];
            }
            rest = after;
            self.unclear |= first.is_open();
            if option == "-" {
                break;
            }
            if option.starts_with('-') {
                self.unclear |= !option.contains('=');
            } else if self.takes_next(wrapper, option) {
                rest = rest.get(1..).unwrap_or_default();
            }
        }
        let command = rest.get(wrapper.operands..).unwrap_or_default();
        match wrapper.name {
            "sudo" | "doas" => self.unclear |= command.is_empty(),
            "watch" => {
                self.text(command, depth);
                return &[];
            }
            _ => {}
        }
        command
    }

    /// True when the value of the last option is the next word.
    fn takes_next(&mut self, wrapper: &Wrapper, options: &str) -> bool {
        let mut letters = options.chars();
        while let Some(letter) = letters.next() {
            if wrapper.valued.contains(letter) {
                return letters.as_str().is_empty();
            }
            self.unclear |= !wrapper.flags.contains(letter);
        }
        false
    }
}
