use std::net::Ipv4Addr;
use std::sync::LazyLock;

use regex::Regex;

use crate::lookalike::mixes_alphabets;

const SHORTENERS: [&str; 16] = [
    "bit.ly",
    "buff.ly",
    "cutt.ly",
    "goo.gl",
    "is.gd",
    "lnkd.in",
    "ow.ly",
    "rb.gy",
    "rebrand.ly",
    "shorturl.at",
    "t.co",
    "t.ly",
    "tiny.cc",
    "tinyurl.com",
    "tr.im",
    "v.gd",
];

static URL: LazyLock<Regex> = LazyLock::new(|| {
    let url = Regex::new(r#"(?i)\bhttps?://([^\s/?\#<>"'`\\)}|]+)"#);
    url.expect("the pattern is valid")
});

pub(crate) struct Link {
    pub(crate) at: usize,
    pub(crate) host: String,
    pub(crate) is_odd: bool,
}

/// Finds web addresses, except those of this computer.
pub(crate) fn find(text: &str) -> impl Iterator<Item = Link> {
    URL.captures_iter(text).filter_map(|found| {
        let at = found.get(0)?.start();
        let host = host(found.get(1)?.as_str());
        let is_local = host == "localhost" || host.ends_with(".localhost") || host == "[::1]";
        let address = host.parse::<Ipv4Addr>().ok();
        let is_private = address.is_some_and(is_private);
        let is_name = host.contains(char::is_alphanumeric) && !host.contains(['$', '{', '*']);
        (is_name && !is_local && !is_private).then(|| Link {
            at,
            is_odd: is_odd(&host, address),
            host,
        })
    })
}

fn host(authority: &str) -> String {
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = match host.strip_prefix('[') {
        Some(rest) => {
            let address = rest.split(']').next().unwrap_or_default();
            return format!("[{address}]");
        }
        None => host.split([':', ']', ',']).next().unwrap_or_default(),
    };
    host.trim_end_matches(['.', '*', '_']).to_lowercase()
}

fn is_odd(host: &str, address: Option<Ipv4Addr>) -> bool {
    let is_number = host.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let is_lookalike = host.split('.').any(|label| label.starts_with("xn--"));
    address.is_some()
        || is_number
        || host.starts_with('[')
        || is_lookalike
        || mixes_alphabets(host)
        || SHORTENERS.contains(&host.trim_start_matches("www."))
}

fn is_private(address: Ipv4Addr) -> bool {
    address.is_loopback() || address.is_private() || address.is_unspecified()
}
