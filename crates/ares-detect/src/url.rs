use std::ops::Range;

use crate::finding::{Candidate, Kind};
use crate::heuristics::is_placeholder;
use crate::pattern::Pattern;

static WITH_PASSWORD: Pattern =
    Pattern::new(r#"[A-Za-z][A-Za-z0-9+]{1,20}://[^\s:/@"'<>?#]*:[^\s/@"'<>]+@[^\s/@"'<>`]+"#);

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for found in WITH_PASSWORD.matches(text) {
        let url = found.as_str();
        if let Some((scheme, password)) = split(url)
            && let Some(kind) = kind_of(scheme)
            && !is_placeholder(&url[password.clone()])
            && !is_user_name(url, &password)
        {
            let value = found.start() + password.start..found.start() + password.end;
            out.push(Candidate::with_value(kind, found.range(), value));
        }
    }
}

fn split(url: &str) -> Option<(&str, Range<usize>)> {
    let scheme = url.find("://")?;
    let user = scheme + "://".len();
    let start = user + url[user..].find(':')? + 1;
    let end = start + url[start..].find('@')?;
    Some((&url[..scheme], start..end))
}

/// `stock:stock@` is the usual login of a database on the developer's own computer.
fn is_user_name(url: &str, password: &Range<usize>) -> bool {
    let user = url[..password.start - 1].rsplit('/').next();
    user == Some(&url[password.clone()])
}

fn kind_of(scheme: &str) -> Option<Kind> {
    let scheme = scheme.to_ascii_lowercase();
    match scheme.split('+').next()? {
        "http" | "https" | "ftp" | "ftps" | "sftp" | "smtp" | "smtps" | "imap" | "imaps"
        | "ldap" | "ldaps" => Some(Kind::UrlCredentials),
        "postgres" | "postgresql" | "mysql" | "mariadb" | "mssql" | "sqlserver" | "clickhouse" => {
            Some(Kind::ConnectionString)
        }
        "mongodb" | "redis" | "rediss" | "amqp" | "amqps" => Some(Kind::ConnectionString),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_compiles() {
        assert!(WITH_PASSWORD.get().is_some());
    }
}
