use std::mem;

const MAX_DEPTH: usize = 8;
const MAX_LINES: usize = 256;
const KEYWORDS: [&str; 14] = [
    "!", "{", "}", "if", "then", "elif", "else", "fi", "while", "until", "do", "done", "esac",
    "coproc",
];
const LISTS: [&str; 3] = ["for", "select", "case"];
/// Variables that hold one folder, so `$HOME/bin/tool` still names its program.
const FOLDERS: [&str; 4] = ["HOME", "PWD", "TMPDIR", "CLAUDE_PROJECT_DIR"];

/// The simple commands of a shell script, each as a list of words.
#[derive(Debug, Default)]
pub(crate) struct Script {
    pub(crate) lines: Vec<Vec<Word>>,
    /// Some part could not be read.
    pub(crate) unclear: bool,
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Word {
    pub(crate) text: String,
    /// Where the first part is that is only known when the command runs.
    open_at: Option<usize>,
    is_end_open: bool,
    may_split: bool,
    is_quoted: bool,
}

impl Word {
    pub(crate) fn is_open(&self) -> bool {
        self.open_at.is_some()
    }

    /// The program that this word starts, without its folder.
    pub(crate) fn program(&self) -> Option<&str> {
        if self.is_end_open || self.may_split {
            return None;
        }
        let name = self.text.rsplit('/').next()?.trim_start_matches('=');
        (!name.is_empty()).then_some(name)
    }

    pub(crate) fn is_unquoted(&self, text: &str) -> bool {
        !self.is_quoted && !self.is_open() && self.text == text
    }

    pub(crate) fn is_assignment(&self) -> bool {
        let Some(at) = self.text.find('=') else {
            return false;
        };
        let name = self.text[..at].trim_end_matches('+');
        let name = name.split('[').next().unwrap_or_default();
        let is_valid = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let is_name = !name.is_empty() && name.chars().all(is_valid);
        is_name && self.open_at.is_none_or(|open| open > at)
    }

    fn push(&mut self, c: char) {
        self.text.push(c);
        if c == '/' {
            self.is_end_open = false;
        }
    }

    fn open(&mut self, may_split: bool) {
        self.open_at.get_or_insert(self.text.len());
        self.is_end_open = true;
        self.may_split |= may_split;
    }
}

struct Heredoc {
    end: String,
    strips_tabs: bool,
    expands: bool,
}

struct Reader<'t> {
    rest: &'t str,
    depth: usize,
    script: Script,
    heredocs: Vec<Heredoc>,
}

pub(crate) fn read(text: &str) -> Script {
    read_at(text, 0)
}

fn read_at(text: &str, depth: usize) -> Script {
    let mut reader = Reader {
        rest: text,
        depth,
        script: Script::default(),
        heredocs: Vec::new(),
    };
    reader.list(false);
    reader.script
}

impl<'t> Reader<'t> {
    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }

    fn eat(&mut self, start: &str) -> bool {
        let rest = self.rest.strip_prefix(start);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn take(&mut self, len: usize) -> &'t str {
        let (taken, rest) = self.rest.split_at(len);
        self.rest = rest;
        taken
    }

    fn give_up(&mut self) {
        self.script.unclear = true;
        self.rest = "";
    }

    /// Reads commands up to the end, or up to the closing parenthesis.
    fn list(&mut self, is_nested: bool) {
        let mut line = Vec::new();
        let mut open_cases = 0usize;
        let mut in_pattern = false;
        loop {
            self.skip_blanks();
            let Some(c) = self.peek() else {
                self.script.unclear |= is_nested;
                break;
            };
            match c {
                '\n' => {
                    self.next();
                    self.finish(&mut line);
                    self.skip_heredocs();
                }
                '<' | '>' => self.redirect(),
                '&' if self.rest.starts_with("&>") => self.redirect(),
                '|' | '(' if in_pattern => {
                    self.next();
                    line.clear();
                }
                ')' if in_pattern => {
                    self.next();
                    line.clear();
                    in_pattern = false;
                }
                ';' | '&' | '|' => {
                    in_pattern |= open_cases > 0 && self.rest.starts_with(";;");
                    self.next();
                    self.finish(&mut line);
                }
                '#' => {
                    let end = self.rest.find('\n').unwrap_or(self.rest.len());
                    self.take(end);
                }
                '(' => {
                    self.finish(&mut line);
                    self.parentheses();
                }
                ')' => {
                    self.next();
                    self.finish(&mut line);
                    if is_nested {
                        return;
                    }
                }
                _ => {
                    let word = self.word();
                    // `name=(a b)` and `name+=(a b)` hold data, also behind `declare`.
                    let is_list = !word.is_quoted && word.text.ends_with('=');
                    if is_list && word.is_assignment() && self.eat("(") {
                        self.array();
                    }
                    if line.iter().all(is_keyword) {
                        if word.is_unquoted("case") {
                            open_cases += 1;
                            in_pattern = true;
                        } else if word.is_unquoted("esac") {
                            open_cases = open_cases.saturating_sub(1);
                            in_pattern = false;
                        }
                    }
                    let is_number = !word.is_quoted && is_number(&word.text);
                    if !(is_number && self.rest.starts_with(['<', '>'])) {
                        line.push(word);
                    }
                }
            }
        }
        self.finish(&mut line);
    }

    /// Reads the words of an array up to its `)`. They are not commands, but what is substituted
    /// in them runs.
    fn array(&mut self) {
        loop {
            self.skip_blanks();
            match self.peek() {
                Some(')') => {
                    self.next();
                    return;
                }
                Some('\n') => {
                    self.next();
                    self.skip_heredocs();
                }
                Some('#') => {
                    let end = self.rest.find('\n').unwrap_or(self.rest.len());
                    self.take(end);
                }
                Some('<' | '>') => self.redirect(),
                // Not valid in an array, or it never ends.
                Some(';' | '&' | '|' | '(') | None => return self.give_up(),
                Some(_) => {
                    self.word();
                }
            }
        }
    }

    fn finish(&mut self, line: &mut Vec<Word>) {
        let line = mem::take(line);
        if line.is_empty() {
            return;
        }
        if self.script.lines.len() < MAX_LINES {
            self.script.lines.push(line);
        } else {
            self.script.unclear = true;
        }
    }

    fn skip_blanks(&mut self) {
        while self.eat(" ") || self.eat("\t") || self.eat("\\\n") {}
    }

    /// Skips the file name, but reads the commands inside it.
    fn redirect(&mut self) {
        if self.eat("<(") || self.eat(">(") {
            self.nested();
            return;
        }
        if self.eat("<<") && !self.eat("<") {
            let strips_tabs = self.eat("-");
            self.skip_blanks();
            let word = self.word();
            self.heredocs.push(Heredoc {
                end: word.text,
                strips_tabs,
                expands: !word.is_quoted,
            });
            return;
        }
        while self.eat("&") || self.eat("|") || self.eat("<") || self.eat(">") {
            if self.rest.starts_with('(') {
                self.next();
                self.nested();
                return;
            }
        }
        self.skip_blanks();
        self.word();
    }

    fn skip_heredocs(&mut self) {
        for heredoc in mem::take(&mut self.heredocs) {
            let mut body_len = 0;
            let mut end_len = 0;
            for line in self.rest.split_inclusive('\n') {
                let mut text = line.trim_end_matches('\n');
                if heredoc.strips_tabs {
                    text = text.trim_start_matches('\t');
                }
                if text == heredoc.end {
                    end_len = line.len();
                    break;
                }
                body_len += line.len();
            }
            let body = self.take(body_len);
            self.take(end_len);
            if heredoc.expands {
                let after = mem::replace(&mut self.rest, body);
                self.quoted(&mut Word::default(), None);
                self.rest = after;
            }
        }
    }

    fn word(&mut self) -> Word {
        let mut word = Word::default();
        let mut in_braces = false;
        while let Some(c) = self.peek() {
            match c {
                ' ' | '\t' | '\n' | ';' | '&' | '|' | '<' | '>' | '(' | ')' => break,
                '$' | '`' => {
                    self.expansion(&mut word, false);
                    continue;
                }
                _ => self.next(),
            };
            match c {
                '\\' => {
                    word.is_quoted = true;
                    if let Some(c) = self.next().filter(|c| *c != '\n') {
                        word.push(c);
                    }
                }
                '\'' => self.literal(&mut word),
                '"' => self.quoted(&mut word, Some('"')),
                '*' | '?' | '[' => {
                    word.open(true);
                    word.push(c);
                }
                ',' if in_braces => word.open(true),
                _ => {
                    in_braces |= c == '{';
                    word.push(c);
                }
            }
        }
        if !word.is_quoted && matches!(word.text.as_str(), "[" | "[[") {
            word.open_at = None;
            word.is_end_open = false;
            word.may_split = false;
        }
        word
    }

    fn literal(&mut self, word: &mut Word) {
        word.is_quoted = true;
        let Some(end) = self.rest.find('\'') else {
            self.give_up();
            return;
        };
        self.take(end).chars().for_each(|c| word.push(c));
        self.next();
    }

    /// Reads text in which only variables and substitutions have a meaning.
    fn quoted(&mut self, word: &mut Word, end: Option<char>) {
        word.is_quoted = true;
        while let Some(c) = self.peek() {
            if matches!(c, '$' | '`') {
                self.expansion(word, true);
                continue;
            }
            self.next();
            if Some(c) == end {
                return;
            }
            if c != '\\' {
                word.push(c);
                continue;
            }
            match self.next() {
                Some('\n') | None => {}
                Some(c) if matches!(c, '$' | '`' | '"' | '\\') => word.push(c),
                Some(c) => {
                    word.push('\\');
                    word.push(c);
                }
            }
        }
        self.script.unclear |= end.is_some();
    }

    fn expansion(&mut self, word: &mut Word, is_quoted: bool) {
        if self.eat("`") {
            self.backticks();
            word.open(!is_quoted);
            return;
        }
        self.next();
        match self.peek() {
            Some('(') => {
                self.parentheses();
                word.open(!is_quoted);
            }
            Some('{') => {
                let name = self.braces();
                word.open(!is_quoted && !FOLDERS.contains(&name));
            }
            Some('\'') if !is_quoted => self.escaped_literal(word),
            Some('"') if !is_quoted => {
                self.next();
                self.quoted(word, Some('"'));
            }
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                let is_name = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
                let len = self.rest.bytes().take_while(is_name).count();
                let name = self.take(len);
                word.open(!is_quoted && !FOLDERS.contains(&name));
            }
            Some(c) if c.is_ascii_digit() || "?!#@*$-".contains(c) => {
                self.next();
                word.open(!is_quoted);
            }
            _ => word.push('$'),
        }
    }

    /// `$'…'` can spell any character with an escape.
    fn escaped_literal(&mut self, word: &mut Word) {
        self.next();
        word.is_quoted = true;
        while let Some(c) = self.next() {
            match c {
                '\'' => return,
                '\\' => {
                    self.next();
                    word.open(false);
                }
                _ => word.push(c),
            }
        }
        self.script.unclear = true;
    }

    fn backticks(&mut self) {
        let mut body = String::new();
        while let Some(c) = self.next() {
            match c {
                '`' => {
                    self.read_inner(&body);
                    return;
                }
                '\\' => {
                    let next = self.next();
                    if !matches!(next, Some('`' | '\\' | '$')) {
                        body.push('\\');
                    }
                    body.extend(next);
                }
                _ => body.push(c),
            }
        }
        self.script.unclear = true;
    }

    fn read_inner(&mut self, text: &str) {
        if self.depth >= MAX_DEPTH {
            self.script.unclear = true;
            return;
        }
        let inner = read_at(text, self.depth + 1);
        self.script.unclear |= inner.unclear;
        for mut line in inner.lines {
            self.finish(&mut line);
        }
    }

    /// Skips `{…}` and returns what is inside.
    fn braces(&mut self) -> &'t str {
        let mut depth = 0usize;
        let end = self.rest.find(|c: char| {
            depth += usize::from(c == '{');
            depth -= usize::from(c == '}');
            depth == 0
        });
        let Some(end) = end else {
            self.give_up();
            return "";
        };
        let inside = &self.take(end + 1)[1..end];
        self.script.unclear |= inside.contains("$(") || inside.contains(['`', '"', '\'', '\\']);
        inside
    }

    fn parentheses(&mut self) {
        let Some(len) = arithmetic_len(self.rest) else {
            self.next();
            self.nested();
            return;
        };
        let inside = self.take(len);
        self.script.unclear |= inside.contains("$(") || inside.contains(['`', '"', '\'']);
    }

    fn nested(&mut self) {
        if self.depth >= MAX_DEPTH {
            self.give_up();
            return;
        }
        self.depth += 1;
        self.list(true);
        self.depth -= 1;
    }
}

/// `((1 + 2))` is arithmetic, but `((a); b)` runs two commands.
fn arithmetic_len(text: &str) -> Option<usize> {
    if !text.starts_with("((") {
        return None;
    }
    let mut depth = 0usize;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 2 => return text[at..].starts_with("))").then_some(at + 2),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn is_keyword(word: &Word) -> bool {
    KEYWORDS.iter().any(|keyword| word.is_unquoted(keyword))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Drops the words before the program: keywords and assignments. Loops and choices over a list
/// of words run nothing by themselves.
pub(crate) fn without_prefix(mut words: &[Word]) -> &[Word] {
    while let Some((first, rest)) = words.split_first() {
        words = match first {
            word if is_keyword(word) || word.is_assignment() => rest,
            word if word.is_unquoted("function") => rest.get(1..).unwrap_or_default(),
            word if LISTS.iter().any(|list| word.is_unquoted(list)) => return &[],
            _ => return words,
        };
    }
    words
}
