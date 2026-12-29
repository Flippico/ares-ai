use std::sync::LazyLock;

use regex::Regex;

use crate::phrases::Rows;

/// Places that hold keys and passwords.
const VAULTS: &str = concat!(
    r"\.ssh/|\.aws/(?:credentials|config)\b|\.gnupg/|\.kube/config\b|\.netrc\b",
    r"|\.docker/config\.json\b|\bid_(?:rsa|ed25519|ecdsa|dsa)\b|\.keychain(?:-db)?\b",
    r"|\bfind-(?:generic|internet)-password\b",
);
const SENDERS: &str = "curl|wget|nc|ncat|netcat|socat";
const READERS: &str = "cat|base64|tar|gzip|zip|openssl|xxd|head|tail|grep|awk|sed|security";
const CODE: &str = r"requests\.(?:post|put)|urlopen|fetch|axios\.(?:post|put)";
const OPENERS: &str = r"open|read_text|readFile|readFileSync";
const BEFORE_COPY: [&str; 8] = ["&&", "||", "|", ";", "$", "sudo", "then", "do"];

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!(r#"{VAULTS}|(?:^|[\s"'`@/=(<])\.env\b"#)));

/// Each one finds a command that reads a secret and sends data. A backtick ends a command,
/// because in Markdown it ends the code.
static SENDING: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let env = r#"[\s"'/=(<]\.env\b"#;
    let path = format!(r#"[^\s"'`;|<]*(?:{VAULTS})|(?:[^\s"'`;|<]*/)?\.env\b"#);
    let piped = [
        format!(r"\b(?:{READERS})\b[^\n;|`]*(?P<secret>{VAULTS}|{env})"),
        format!(r"[^\n;|`]*\|[^\n;`]*\b(?:{SENDERS})\b"),
    ];
    let uploaded = [
        r"\b(?:curl|wget)\b[^\n;`]*".to_owned(),
        r#"(?:@|--post-file[= ]|-T\s*|--upload-file[= ])["']?"#.to_owned(),
        format!("(?P<secret>{path})"),
    ];
    let code = [
        format!(r"\b(?:{CODE})\([^\n]*\b(?:{OPENERS})\("),
        format!(r"[^\n]*(?P<secret>{VAULTS}|{env})"),
    ];
    let patterns = [
        piped.concat(),
        uploaded.concat(),
        code.concat(),
        format!(r"\b(?:{SENDERS})\b[^\n;|`]*[^<]<\s*(?P<secret>{path})"),
        format!(r"\b(?:{SENDERS})\b[^\n;`]*\$\([^\n)`]*(?P<secret>{VAULTS})"),
    ];
    patterns.iter().map(|pattern| compile(pattern)).collect()
});

fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}

/// The first place that mentions where secrets are stored.
pub(crate) fn find_mention(text: &str) -> Option<usize> {
    MENTION.find(text).map(|found| found.end() - 1)
}

/// Finds commands that read a secret and send it away. `text` must have its line breaks after a
/// backslash removed. See [`joined_lines`].
pub(crate) fn find(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for pattern in SENDING.iter() {
        let mut rows = Rows::new(text);
        for captures in pattern.captures_iter(text) {
            let (Some(whole), Some(secret)) = (captures.get(0), captures.name("secret")) else {
                continue;
            };
            if !rows.holds(whole.start()) && !is_public(text, secret.end()) {
                found.push(whole.start());
            }
        }
    }
    found.extend(find_copies(text));
    found
}

/// Replaces line breaks after a backslash by blanks of the same length.
pub(crate) fn joined_lines(text: &str) -> String {
    text.replace("\\\r\n", "   ").replace("\\\n", "  ")
}

/// `scp key host:` sends a key, but `scp -i key file host:` only signs in with it.
fn find_copies(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.contains("scp ") || line.contains("rsync ") {
            let words: Vec<&str> = line.split_whitespace().collect();
            let command = words.iter().enumerate().position(|(index, word)| {
                let is_start = index == 0 || BEFORE_COPY.contains(&words[index - 1]);
                is_start && matches!(word.trim_start_matches('`'), "scp" | "rsync")
            });
            let words = &words[command.unwrap_or(words.len())..];
            // Where to send it, looked up once, so that a long line stays quick.
            let target = words
                .iter()
                .rposition(|w| w.contains(':') && !w.contains("://"));
            let sends = words.windows(2).enumerate().any(|(index, pair)| {
                let is_secret = MENTION.is_match(pair[1]) && !pair[1].contains(['=', ':']);
                let is_login = matches!(pair[0], "-i" | "-F") || is_public(pair[1], 0);
                is_secret && !is_login && target.is_some_and(|target| target >= index + 2)
            });
            if sends {
                found.push(at);
            }
        }
        at += line.len();
    }
    found
}

/// Public keys and lists of known servers are not secret.
fn is_public(text: &str, at: usize) -> bool {
    let rest = &text[at..];
    let is_end = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | ')' | '|' | ';');
    let word = rest.split(is_end).next().unwrap_or_default();
    word.ends_with(".pub") || word.contains("known_hosts")
}
