mod common;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use ares_account::{Account, BrowserSignIn, Client, Failure, Phase, SignIn};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::{Service, http, mac, session};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::tempdir;
use url::Url;

/// The service: it gives out the token once, for the code "good" and the verifier of `challenge`.
fn api(challenge: Arc<Mutex<String>>) -> String {
    http::serve(move |request| {
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        let verifier = body["verifier"].as_str().unwrap();
        let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier));
        let mut challenge = challenge.lock().unwrap();
        let is_right = request.line == "POST /v1/app-sign-in/token HTTP/1.1"
            && verifier.len() == 43
            && body["code"] == "good"
            && std::mem::take(&mut *challenge) == hash;
        match is_right {
            true => (
                200,
                json!({ "accessToken": "user-token" }).to_string().into(),
            ),
            false => (401, br#"{"error":"unauthorized"}"#.to_vec()),
        }
    })
}

struct Browser {
    port: u16,
    state: String,
    shown: Url,
}

impl Browser {
    /// Sends a request to the app and returns the whole answer.
    fn get(&self, target: &str, host: &str) -> String {
        let mut app = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(app, "GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut answer = String::new();
        app.read_to_string(&mut answer).unwrap();
        answer
    }

    fn come_back(&self, code: &str) -> String {
        let target = format!("/signed-in?code={code}&state={}", self.state);
        self.get(&target, &format!("127.0.0.1:{}", self.port))
    }
}

type Token = JoinHandle<Result<(), Failure>>;

fn sign_in() -> (BrowserSignIn, Receiver<Browser>) {
    let challenge = Arc::new(Mutex::new(String::new()));
    let client = Client::new(&api(Arc::clone(&challenge)));
    let page = Url::parse("https://ares.example/connect").unwrap();
    let (sender, opened) = channel();
    let sign_in = BrowserSignIn::new(client, page, move |url| {
        let values: HashMap<String, String> = url.query_pairs().into_owned().collect();
        challenge.lock().unwrap().clone_from(&values["challenge"]);
        let port = values["port"].parse().unwrap();
        let state = values["state"].clone();
        let shown = url.clone();
        sender.send(Browser { port, state, shown }).unwrap();
        Ok(())
    });
    (sign_in, opened)
}

fn start() -> (Token, Browser) {
    let (sign_in, opened) = sign_in();
    let token = thread::spawn(move || sign_in.token(&|| false).map(drop));
    (token, opened.recv().unwrap())
}

#[test]
fn opens_the_page_with_new_values_and_without_the_verifier() {
    let ((_first, one), (_second, two)) = (start(), start());
    assert!(
        one.shown
            .as_str()
            .starts_with("https://ares.example/connect?port=")
    );
    let names: Vec<_> = one.shown.query_pairs().map(|(name, _)| name).collect();
    assert_eq!(names, ["port", "state", "challenge"]);
    assert_eq!(one.state.len(), 43);
    assert_ne!(one.state, two.state);
}

#[test]
fn gets_the_token_for_the_code() {
    let (token, browser) = start();
    let answer = browser.come_back("good");
    assert!(answer.starts_with("HTTP/1.1 200 OK"));
    assert!(answer.contains("You’re signed in"));
    assert!(!answer.contains("user-token") && !answer.contains(&browser.state));
    token.join().unwrap().unwrap();
    assert!(TcpStream::connect(("127.0.0.1", browser.port)).is_err());
}

#[test]
fn ignores_what_other_pages_send() {
    let (token, browser) = start();
    let here = format!("127.0.0.1:{}", browser.port);
    let state = &browser.state;
    let right = format!("/signed-in?code=good&state={state}");
    for (target, host) in [
        ("/favicon.ico", here.as_str()),
        ("/signed-in?code=good", &here),
        ("/signed-in?code=good&state=guess", &here),
        (&format!("/signed-in?state={state}"), &here),
        (&format!("{right}&state={state}"), &here),
        (&format!("/other?code=good&state={state}"), &here),
        (&right, "evil.example"),
        (&right, &format!("localhost:{}", browser.port)),
    ] {
        let answer = browser.get(target, host);
        assert!(answer.starts_with("HTTP/1.1 404"), "{target} {host}");
    }
    assert!(!token.is_finished());
    assert!(browser.come_back("good").starts_with("HTTP/1.1 200"));
    token.join().unwrap().unwrap();
}

#[test]
fn an_idle_connection_or_a_long_request_does_not_stop_it() {
    let (token, browser) = start();
    let idle = TcpStream::connect(("127.0.0.1", browser.port)).unwrap();
    let mut long = TcpStream::connect(("127.0.0.1", browser.port)).unwrap();
    let _ = long.write_all(&vec![b'a'; 64 * 1024]);
    assert!(browser.come_back("good").starts_with("HTTP/1.1 200"));
    token.join().unwrap().unwrap();
    drop(idle);
}

#[test]
fn says_when_the_code_is_refused() {
    let (token, browser) = start();
    let answer = browser.come_back("bad");
    assert!(answer.contains("Signing in didn’t work"));
    let refused = token.join().unwrap();
    assert!(matches!(refused, Err(Failure::Refused { status: 401, .. })));
}

#[test]
fn stops_when_the_user_cancels_or_no_browser_opens() {
    let (sign_in, _opened) = sign_in();
    assert!(matches!(sign_in.token(&|| true), Err(Failure::Cancelled)));
    let page = Url::parse("https://ares.example/connect").unwrap();
    let sign_in = BrowserSignIn::new(Client::new("http://127.0.0.1:9"), page, |_| {
        Err(std::io::Error::other("no browser"))
    });
    assert!(matches!(sign_in.token(&|| false), Err(Failure::Io(_))));
}

#[test]
fn a_mac_gets_its_license_this_way() {
    let service = Service::start();
    let dir = tempdir().unwrap();
    let (session, _) = session(&service, dir.path());
    let (sign_in, opened) = sign_in();
    let account = Account::new(session, Some(Box::new(sign_in)), mac);
    let number = account.start().unwrap();
    thread::scope(|scope| {
        let finished = scope.spawn(|| account.finish(number));
        opened.recv().unwrap().come_back("good");
        finished.join().unwrap().unwrap();
    });
    assert_eq!(account.phase(), Phase::SignedIn);
}
