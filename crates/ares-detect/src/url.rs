use crate::finding::{Candidate, Kind};
use crate::heuristics::is_placeholder;
use crate::pattern::Pattern;

static WITH_PASSWORD: Pattern =
    Pattern::new(r#"[A-Za-z][A-Za-z0-9+]{1,20}://[^\s:/@"'<>?#]*:[^\s/@"'<>]+@[^\s/@"'<>`]+"#);

pub(crate) fn detect(text: &str, out: &mut Vec<Candidate>) {
    for found in WITH_PASSWORD.matches(text) {
        if let Some((scheme, password)) = split(found.as_str())
            && let Some(kind) = kind_of(scheme)
            && !is_placeholder(password)
        {
            out.push(Candidate::new(kind, found.range()));
        }
    }
}

fn split(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let (_, rest) = rest.split_once(':')?;
    let (password, _) = rest.split_once('@')?;
    Some((scheme, password))
}

fn kind_of(scheme: &str) -> Option<Kind> {
    let scheme = scheme.to_ascii_lowercase();
    match scheme.split('+').next()? {
        "http" | "https" => Some(Kind::UrlCredentials),
        "postgres" | "postgresql" | "mysql" | "mariadb" => Some(Kind::ConnectionString),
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
