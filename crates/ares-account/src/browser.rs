//! The sign-in in the browser: a return address on this Mac, `state`, PKCE and a code that works once.
//!
//! The page of the service asks for the password, so Ares AI never sees it. The code that comes back
//! is worth nothing without the verifier, and that never leaves this process before the exchange.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use url::Url;
use zeroize::Zeroizing;

use crate::account::LONGEST_SIGN_IN;
use crate::{Client, Failure, SignIn, UserToken};

const RETURN_PATH: &str = "/signed-in";
const PAUSE: Duration = Duration::from_millis(50);
/// Browsers open connections in advance and send nothing, so one must not hold up the others.
const LONGEST_REQUEST: Duration = Duration::from_secs(1);
const MAX_REQUEST: usize = 16 * 1024;

type Open = Box<dyn Fn(&Url) -> io::Result<()> + Send + Sync>;

pub struct BrowserSignIn {
    client: Client,
    /// The sign-in page of the service, without the values of one sign-in.
    page: Url,
    open: Open,
}

impl BrowserSignIn {
    /// `open` shows an address in the user's browser.
    pub fn new(
        client: Client,
        page: Url,
        open: impl Fn(&Url) -> io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        let open = Box::new(open);
        Self { client, page, open }
    }
}

impl SignIn for BrowserSignIn {
    fn token(&self, is_cancelled: &dyn Fn() -> bool) -> Result<UserToken, Failure> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let (state, verifier) = (random()?, random()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

        let mut page = self.page.clone();
        page.query_pairs_mut()
            .append_pair("port", &port.to_string())
            .append_pair("state", &state)
            .append_pair("challenge", &challenge);
        (self.open)(&page)?;

        let since = Instant::now();
        while !is_cancelled() && since.elapsed() < LONGEST_SIGN_IN {
            let mut browser = match listener.accept() {
                Ok((browser, _)) => browser,
                Err(_) => {
                    thread::sleep(PAUSE);
                    continue;
                }
            };
            let Some(request) = request(&mut browser) else {
                continue;
            };
            let Some(code) = code(&request, port, &state) else {
                answer(&mut browser, "404 Not Found", "This page doesn’t exist", "");
                continue;
            };
            let token = self.client.redeem(&code, &verifier);
            match &token {
                Ok(_) => answer(
                    &mut browser,
                    "200 OK",
                    "You’re signed in",
                    "Go back to Ares AI. You can close this page.",
                ),
                Err(_) => answer(
                    &mut browser,
                    "502 Bad Gateway",
                    "Signing in didn’t work",
                    "Go back to Ares AI and try again. You can close this page.",
                ),
            }
            return token;
        }
        Err(Failure::Cancelled)
    }
}

/// 32 random bytes as text.
fn random() -> Result<Zeroizing<String>, Failure> {
    let mut bytes = Zeroizing::new([0_u8; 32]);
    getrandom::fill(bytes.as_mut_slice()).map_err(|_| io::Error::other("no random"))?;
    Ok(Zeroizing::new(URL_SAFE_NO_PAD.encode(bytes.as_slice())))
}

/// The head of one request. `None` when it is late, too long or not text.
fn request(browser: &mut TcpStream) -> Option<Zeroizing<String>> {
    browser.set_nonblocking(false).ok()?;
    browser.set_write_timeout(Some(LONGEST_REQUEST)).ok()?;
    let since = Instant::now();
    let mut head = Zeroizing::new(Vec::with_capacity(MAX_REQUEST));
    let mut part = Zeroizing::new([0_u8; 1024]);
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let left = LONGEST_REQUEST.checked_sub(since.elapsed())?;
        browser.set_read_timeout(Some(left.max(PAUSE))).ok()?;
        let count = match browser.read(part.as_mut_slice()) {
            Ok(0) => return None,
            Ok(count) => count,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        if head.len() + count > MAX_REQUEST {
            return None;
        }
        head.extend_from_slice(&part[..count]);
    }
    str::from_utf8(&head)
        .ok()
        .map(|head| Zeroizing::new(head.to_owned()))
}

/// The code, when this is the answer to our own sign-in. Any page can call an address on this Mac,
/// so everything else is ignored and the sign-in goes on.
fn code(request: &str, port: u16, state: &str) -> Option<Zeroizing<String>> {
    let mut lines = request.split("\r\n");
    let target = lines
        .next()?
        .strip_prefix("GET ")?
        .strip_suffix(" HTTP/1.1")?;
    let here = format!("127.0.0.1:{port}");
    let mut hosts = lines
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"));
    if hosts.next()?.1.trim() != here || !target.starts_with('/') {
        return None;
    }
    let address = Url::parse(&format!("http://{here}{target}")).ok()?;
    let one = |name: &str| {
        let mut values = address.query_pairs().filter(|(key, _)| key == name);
        let value = values.next()?.1.into_owned();
        values.next().is_none().then_some(value)
    };
    let is_ours = address.path() == RETURN_PATH && one("state")? == state;
    is_ours.then(|| one("code")).flatten().map(Zeroizing::new)
}

/// The browser may be gone already, and that changes nothing.
fn answer(browser: &mut TcpStream, status: &str, title: &str, text: &str) {
    let page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"color-scheme\" \
         content=\"light dark\"><title>{title} – Ares AI</title><style>body{{font:17px/1.5 \
         -apple-system,sans-serif;max-width:28rem;margin:20vh auto;padding:0 1.5rem}}h1{{font-size:\
         1.75rem;margin:0 0 .5rem}}p{{margin:0}}</style><h1>{title}</h1><p>{text}</p></html>"
    );
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: \
         nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; \
         frame-ancestors 'none'\r\nConnection: close\r\n\r\n",
        page.len()
    );
    let _ = browser.write_all(head.as_bytes());
    let _ = browser.write_all(page.as_bytes());
    let _ = browser.flush();
}
