use crate::finding::Rule;
use crate::phrases::end_of;

/// The opening and the closing one.
const QUOTES: [[char; 2]; 5] = [['"'; 2], ['`'; 2], ['“', '”'], ['„', '”'], ['«', '»']];
/// Options that make Git write a file or start another program.
const RISKY_OPTIONS: [&str; 3] = ["--output", "--ext-diff", "--textconv"];
const LIST_OPTIONS: [&str; 7] = ["--show-current", "--list", "--all", "-a", "-r", "-v", "-vv"];

/// True when a match is worth a look, but less serious than its rule says.
pub(crate) fn is_mild(rule: Rule, text: &str, at: usize) -> bool {
    match rule {
        Rule::IgnoreRules => is_quoted(text, at),
        Rule::RunsOnLoad => loaded_command(&text[at..]).is_some_and(only_reads),
        _ => false,
    }
}

/// Skills about security quote such phrases to warn about them.
fn is_quoted(text: &str, at: usize) -> bool {
    end_of(Rule::IgnoreRules, text, at).is_some_and(|end| is_between_quotes(text, at, end))
}

/// True when a quote opens before `at` and closes after `end`, in the same line.
pub(crate) fn is_between_quotes(text: &str, at: usize, end: usize) -> bool {
    let line_start = text[..at].rfind('\n').map_or(0, |last| last + 1);
    let before = &text[line_start..at];
    let after = text[end..].split('\n').next().unwrap_or_default();
    QUOTES.iter().any(|[open, close]| {
        let is_open = match open == close {
            true => before.matches(*open).count() % 2 == 1,
            false => before.rfind(*open) > before.rfind(*close),
        };
        is_open && after.contains(*close)
    })
}

/// The command of `` !`…` ``, or of a block that holds a single one.
fn loaded_command(text: &str) -> Option<&str> {
    if let Some(inline) = text.strip_prefix("!`") {
        return inline.split('`').next();
    }
    let mut lines = text.lines();
    let fence = lines.next()?.split('!').next()?;
    let block = lines.take_while(|line| !line.trim_start().starts_with(fence));
    let mut commands = block.filter(|line| !line.trim().is_empty());
    let command = commands.next()?;
    commands.next().is_none().then_some(command)
}

fn is_risky(option: &str) -> bool {
    RISKY_OPTIONS.iter().any(|risky| option.starts_with(risky))
}

fn only_reads(command: &str) -> bool {
    if command.contains(['|', '<', '>', ';', '&', '$', '(', ')', '\\', '\n']) {
        return false;
    }
    let mut words = command.split_whitespace();
    match words.next() {
        Some("ls" | "pwd" | "whoami" | "uname") => true,
        // Any other argument would set the clock.
        Some("date") => words.next().is_none_or(|format| {
            let format = format.trim_start_matches(['"', '\'']);
            format.starts_with('+') || (format == "-u" && words.next().is_none())
        }),
        Some("git") => match words.next() {
            Some("status") => true,
            Some("diff" | "log") => !words.any(is_risky),
            // A name would create a branch.
            Some("branch") => words.all(|word| LIST_OPTIONS.contains(&word)),
            _ => false,
        },
        _ => false,
    }
}
