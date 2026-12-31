use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use ureq::http::Response;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body};
use zeroize::Zeroizing;

use crate::events::Events;
use crate::{DeviceKey, Failure};

const SKILL_APPROVALS: &str = "/v1/device/skill-approvals";
const TENANT: &str = "ares";
const MAX_BYTES: u64 = 256 * 1024;
/// For a page of 500 ratings with long texts.
const MAX_RATINGS_BYTES: u64 = 4 * 1024 * 1024;
const CONNECT: Duration = Duration::from_secs(10);
const WHOLE_CALL: Duration = Duration::from_secs(30);
/// For a whole app on a slow connection.
const DOWNLOAD: Duration = Duration::from_secs(10 * 60);
/// The service sends a comment every 20 seconds.
const SILENCE: Duration = Duration::from_secs(60);

/// The user's token from the browser sign-in. It is wiped from memory when it is dropped.
pub struct UserToken(Zeroizing<String>);

impl UserToken {
    pub fn new(token: String) -> Self {
        Self(Zeroizing::new(token))
    }
}

/// A token of this Mac, which works for 15 minutes.
pub(crate) struct DeviceToken(Zeroizing<String>);

/// What the service shows in the list of the user's Macs.
#[derive(Debug, Clone)]
pub struct MacInfo {
    pub name: String,
    pub app_version: String,
    pub os_version: String,
}

pub struct Client {
    agent: Agent,
    base: String,
}

/// A version of the app that an admin asked this Mac to install. Nothing in it is checked yet.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OfferedUpdate {
    pub version: String,
    pub sha256: String,
    pub size: u64,
    pub signature: String,
}

#[derive(Deserialize)]
struct Offer {
    update: Option<OfferedUpdate>,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
}

/// One of the user's Macs. The id stays in this crate.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mac {
    id: String,
    pub name: String,
    pub last_seen_at: Option<String>,
}

#[derive(Deserialize)]
struct Challenge {
    challenge: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Token {
    access_token: String,
}

impl Client {
    /// Never follows a redirect, so a token goes only to this address.
    pub fn new(base: &str) -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .https_only(base.starts_with("https://"))
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent(concat!("ares-ai/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(CONNECT))
            .timeout_global(Some(WHOLE_CALL))
            .build();
        Self {
            agent: config.into(),
            base: base.trim_end_matches('/').to_owned(),
        }
    }

    /// Trades the code of a sign-in in the browser for the user's token.
    pub(crate) fn redeem(&self, code: &str, verifier: &str) -> Result<UserToken, Failure> {
        let body = json!({ "code": code, "verifier": verifier });
        let token: Token = parse(&self.post("/v1/app-sign-in/token", &body)?)?;
        Ok(UserToken::new(token.access_token))
    }

    pub(crate) fn create_license(&self, user: &UserToken) -> Result<(), Failure> {
        self.post_as_user("/v1/license", user, &json!({}))?;
        Ok(())
    }

    pub(crate) fn claim(&self, user: &UserToken, key: &str, replace: bool) -> Result<(), Failure> {
        let body = json!({ "key": key, "replaceCurrent": replace });
        self.post_as_user("/v1/license/claim", user, &body)?;
        Ok(())
    }

    /// The same key again returns the same Mac.
    pub(crate) fn register(
        &self,
        user: &UserToken,
        key: &DeviceKey,
        mac: &MacInfo,
    ) -> Result<String, Failure> {
        let body = json!({
            "publicKey": key.public(),
            "name": mac.name,
            "appVersion": mac.app_version,
            "osVersion": mac.os_version,
        });
        let answer = self.post_as_user("/v1/license/devices", user, &body)?;
        parse::<Mac>(&answer).map(|mac| mac.id)
    }

    pub(crate) fn macs(&self, user: &UserToken) -> Result<Vec<Mac>, Failure> {
        let request = self.agent.get(self.url("/v1/license/devices"));
        let request = request.header("Authorization", bearer(&user.0));
        parse(&read(request.header("tenant_id", TENANT).call())?)
    }

    pub(crate) fn remove(&self, user: &UserToken, mac: &Mac) -> Result<(), Failure> {
        let url = self.url(&format!("/v1/license/devices/{}", mac.id));
        let request = self.agent.delete(url);
        let request = request.header("Authorization", bearer(&user.0));
        read(request.header("tenant_id", TENANT).call())?;
        Ok(())
    }

    /// Enters a key for the owner of this Mac's license.
    pub(crate) fn claim_here(
        &self,
        token: &DeviceToken,
        key: &str,
        replace: bool,
    ) -> Result<(), Failure> {
        let body = json!({ "key": key, "replaceCurrent": replace });
        let request = self.agent.post(self.url("/v1/device/license/claim"));
        let request = request.header("Authorization", bearer(&token.0));
        read(request.send_json(body))?;
        Ok(())
    }

    /// Proves that this Mac has its key. Only a signature leaves the Mac.
    pub(crate) fn sign_in(&self, id: &str, key: &DeviceKey) -> Result<DeviceToken, Failure> {
        let body = json!({ "deviceId": id });
        let answer = self.post("/v1/device-auth/challenge", &body)?;
        let Challenge { challenge } = parse(&answer)?;
        let signature = key.sign(&format!("ares-ai/device-auth/v1\n{id}\n{challenge}"));
        let body = json!({ "deviceId": id, "challenge": challenge, "signature": signature });
        let answer = self.post("/v1/device-auth/token", &body);
        let answer = answer.map_err(|failure| match failure.is(403, "forbidden") {
            true => Failure::Removed,
            false => failure,
        })?;
        let token: Token = parse(&answer)?;
        Ok(DeviceToken(Zeroizing::new(token.access_token)))
    }

    pub(crate) fn license(&self, token: &DeviceToken) -> Result<Vec<u8>, Failure> {
        self.get("/v1/device/license", Some(token))
    }

    /// The settings for this Mac, or without a token those for everyone.
    pub(crate) fn settings(&self, token: Option<&DeviceToken>) -> Result<Vec<u8>, Failure> {
        match token {
            Some(_) => self.get("/v1/device/app-settings", token),
            None => self.get("/v1/app-settings", None),
        }
    }

    /// What changed in the list of known skills after this revision.
    pub(crate) fn ratings(&self, token: &DeviceToken, after: i64) -> Result<Vec<u8>, Failure> {
        let request = self
            .agent
            .get(self.url(&format!("/v1/device/ratings?after={after}")));
        let request = request.header("Authorization", bearer(&token.0));
        read_up_to(MAX_RATINGS_BYTES, request.call())
    }

    /// How many users have approved the skills that enough users have approved.
    pub(crate) fn skill_approvals(&self, token: &DeviceToken) -> Result<Vec<u8>, Failure> {
        let request = self.agent.get(self.url(SKILL_APPROVALS));
        let request = request.header("Authorization", bearer(&token.0));
        read_up_to(MAX_RATINGS_BYTES, request.call())
    }

    /// Counts the user's approvals of these checksums, or takes them back.
    pub(crate) fn count_approvals(
        &self,
        token: &DeviceToken,
        checksums: &[String],
        withdraw: bool,
    ) -> Result<(), Failure> {
        let list = if withdraw { "withdrawn" } else { "approved" };
        let request = self.agent.post(self.url(SKILL_APPROVALS));
        let request = request.header("Authorization", bearer(&token.0));
        read(request.send_json(json!({ (list): checksums })))?;
        Ok(())
    }

    /// Changes this Mac's name in the user's list.
    pub(crate) fn rename(&self, token: &DeviceToken, mac: &MacInfo) -> Result<(), Failure> {
        let body = json!({
            "name": mac.name,
            "appVersion": mac.app_version,
            "osVersion": mac.os_version,
            "features": [],
        });
        let request = self.agent.post(self.url("/v1/device/state"));
        let request = request.header("Authorization", bearer(&token.0));
        read(request.send_json(body))?;
        Ok(())
    }

    /// Answers a ping of the service, so that it knows that this app is running.
    pub(crate) fn pong(&self, token: &DeviceToken) -> Result<(), Failure> {
        let body = json!({ "appVersion": env!("CARGO_PKG_VERSION") });
        let request = self.agent.post(self.url("/v1/device/pong"));
        let request = request.header("Authorization", bearer(&token.0));
        read(request.send_json(body))?;
        Ok(())
    }

    pub(crate) fn offered_update(
        &self,
        token: &DeviceToken,
    ) -> Result<Option<OfferedUpdate>, Failure> {
        parse::<Offer>(&self.get("/v1/device/update", Some(token))?).map(|offer| offer.update)
    }

    /// At most `size` bytes.
    pub(crate) fn download_update(
        &self,
        token: &DeviceToken,
        size: u64,
    ) -> Result<Vec<u8>, Failure> {
        let request = self.agent.get(self.url("/v1/device/update/archive"));
        let request = request.header("Authorization", bearer(&token.0));
        let request = request.config().timeout_global(Some(DOWNLOAD)).build();
        read_up_to(size, request.call())
    }

    pub(crate) fn report_update_failure(
        &self,
        token: &DeviceToken,
        reason: &str,
    ) -> Result<(), Failure> {
        let request = self.agent.post(self.url("/v1/device/update/failure"));
        let request = request.header("Authorization", bearer(&token.0));
        read(request.send_json(json!({ "reason": reason })))?;
        Ok(())
    }

    pub(crate) fn leave(&self, token: &DeviceToken) -> Result<(), Failure> {
        let request = self.agent.delete(self.url("/v1/device"));
        read(request.header("Authorization", bearer(&token.0)).call())?;
        Ok(())
    }

    /// Listens for changes, for at most `longest`.
    pub(crate) fn events(&self, token: &DeviceToken, longest: Duration) -> Result<Events, Failure> {
        let request = self.agent.get(self.url("/v1/device/events"));
        let request = request.header("Authorization", bearer(&token.0));
        let request = request
            .config()
            .timeout_global(Some(longest))
            .timeout_per_read(Some(SILENCE))
            .build();
        let answer = request.call().map_err(|_| Failure::Offline)?;
        if answer.status().as_u16() != 200 {
            return Err(refusal(answer));
        }
        Ok(Events::new(answer.into_body().into_reader()))
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn get(&self, path: &str, token: Option<&DeviceToken>) -> Result<Vec<u8>, Failure> {
        let mut request = self.agent.get(self.url(path));
        if let Some(token) = token {
            request = request.header("Authorization", bearer(&token.0));
        }
        read(request.call())
    }

    fn post(&self, path: &str, body: &Value) -> Result<Vec<u8>, Failure> {
        read(self.agent.post(self.url(path)).send_json(body))
    }

    fn post_as_user(&self, path: &str, user: &UserToken, body: &Value) -> Result<Vec<u8>, Failure> {
        let request = self.agent.post(self.url(path));
        let request = request.header("Authorization", bearer(&user.0));
        read(request.header("tenant_id", TENANT).send_json(body))
    }
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

fn read(answer: Result<Response<Body>, ureq::Error>) -> Result<Vec<u8>, Failure> {
    read_up_to(MAX_BYTES, answer)
}

fn read_up_to(limit: u64, answer: Result<Response<Body>, ureq::Error>) -> Result<Vec<u8>, Failure> {
    let mut answer = answer.map_err(|_| Failure::Offline)?;
    if !answer.status().is_success() {
        return Err(refusal(answer));
    }
    bytes(&mut answer, limit)
}

fn refusal(mut answer: Response<Body>) -> Failure {
    let status = answer.status().as_u16();
    let refusal = bytes(&mut answer, MAX_BYTES).and_then(|bytes| parse::<Refusal>(&bytes));
    let code = refusal.map(|refusal| refusal.error).unwrap_or_default();
    Failure::Refused { status, code }
}

fn bytes(answer: &mut Response<Body>, limit: u64) -> Result<Vec<u8>, Failure> {
    let body = answer.body_mut().with_config().limit(limit);
    body.read_to_vec().map_err(|_| Failure::Offline)
}

fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Failure> {
    serde_json::from_slice(bytes).map_err(|_| Failure::Unreadable)
}
