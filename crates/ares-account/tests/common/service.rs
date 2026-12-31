use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::http::{Request, serve};

pub const MAC: &str = "00000000-0000-0000-0000-000000000003";

/// What the fake service answers with. A test changes it while the service runs.
pub struct Answers {
    pub is_down: bool,
    pub is_removed: bool,
    /// Something in between answers every request with this status and text.
    pub proxy: Option<(u16, &'static str)>,
    /// What the Mac calls itself.
    pub name: String,
    pub needs_key: bool,
    /// The other Macs of the user. Two fill the license.
    pub macs: Vec<String>,
    pub license: Value,
    pub settings: Value,
    /// The pages of the list of known skills. Every other revision is unknown.
    pub ratings: Vec<Value>,
    /// How many others approved a skill, and what this Mac has approved.
    pub others: Vec<(String, u64)>,
    pub approved: Vec<String>,
    pub events: String,
    pub refuses_pongs: bool,
    /// The update that an admin asked for, and its archive.
    pub update: Value,
    pub archive: Vec<u8>,
    pub update_failure: Option<String>,
    pub public_key: Option<[u8; 32]>,
    pub requests: Vec<String>,
}

pub struct Service {
    pub url: String,
    answers: Arc<Mutex<Answers>>,
}

pub fn seconds_from_now(seconds: i64) -> String {
    let time = OffsetDateTime::now_utc() + Duration::seconds(seconds);
    time.replace_nanosecond(0)
        .unwrap()
        .format(&Rfc3339)
        .unwrap()
}

impl Service {
    pub fn start() -> Self {
        let answers = Arc::new(Mutex::new(Answers {
            is_down: false,
            is_removed: false,
            proxy: None,
            name: String::new(),
            needs_key: false,
            macs: Vec::new(),
            license: json!({
                "type": "ares-ai/license/v1", "deviceId": MAC, "state": "active",
                "licenseKey": "ARES-23456-789AC-DEFGH-JKMNP",
                "plan": "Testing", "features": ["prompt_check"], "version": 1,
                "startsAt": seconds_from_now(-60), "endsAt": null,
                "issuedAt": seconds_from_now(-1), "checkAgainBefore": seconds_from_now(86400)
            }),
            settings: json!({
                "type": "ares-ai/app-settings/v1", "deviceId": MAC,
                "licenseKeyPrompt": "required", "paywall": "on_start_required",
                "plans": [], "texts": {}, "buttonUrl": null, "version": 1
            }),
            ratings: vec![ratings(0, 0, false, json!([]))],
            others: Vec::new(),
            approved: Vec::new(),
            events: String::new(),
            refuses_pongs: false,
            update: Value::Null,
            archive: Vec::new(),
            update_failure: None,
            public_key: None,
            requests: Vec::new(),
        }));
        let shared = Arc::clone(&answers);
        let url = serve(move |request| shared.lock().unwrap().answer(&request));
        Self { url, answers }
    }

    pub fn change(&self, change: impl FnOnce(&mut Answers)) {
        change(&mut self.answers.lock().unwrap());
    }

    pub fn requests(&self) -> Vec<String> {
        std::mem::take(&mut self.answers.lock().unwrap().requests)
    }
}

impl Answers {
    fn answer(&mut self, request: &Request) -> (u16, Vec<u8>) {
        let line = request.line.trim_end_matches(" HTTP/1.1").to_owned();
        self.requests.push(line.clone());
        if let Some((status, text)) = self.proxy {
            return (status, text.as_bytes().to_vec());
        }
        if self.is_down {
            return refusal(503, "service_unavailable");
        }
        let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let is_user = request.header("authorization") == Some("Bearer user-token")
            && request.header("tenant_id") == Some("ares");
        let is_mac = request.header("authorization") == Some("Bearer mac-token");
        if let Some(after) = line.strip_prefix("GET /v1/device/ratings?after=") {
            let after: i64 = after.parse().unwrap();
            let page = self.ratings.iter().find(|page| page["from"] == after);
            return match page {
                Some(page) if is_mac => (200, signed(page)),
                _ => refusal(409, "conflict"),
            };
        }
        match line.as_str() {
            "POST /v1/license" if is_user && self.needs_key => refusal(403, "key_required"),
            "POST /v1/license" if is_user => (200, b"{}".to_vec()),
            "POST /v1/license/claim" if is_user && body["key"] == "ARES-GOOD" => {
                self.needs_key = false;
                (200, b"{}".to_vec())
            }
            "POST /v1/license/claim" if is_user => refusal(422, "invalid_code"),
            "GET /v1/license/devices" if is_user => {
                let mac = |name: &String| {
                    let id = name.replace(' ', "-");
                    json!({ "id": id, "name": name, "lastSeenAt": "2026-12-25T10:00:00.5Z" })
                };
                let macs: Vec<Value> = self.macs.iter().map(mac).collect();
                (200, json!(macs).to_string().into_bytes())
            }
            "DELETE /v1/license/devices/Old-Mac" if is_user => {
                self.macs.retain(|name| name != "Old Mac");
                (204, Vec::new())
            }
            "POST /v1/license/devices" if is_user && self.macs.len() > 1 => {
                refusal(429, "limit_reached")
            }
            "POST /v1/device/license/claim" if is_mac && body["key"] != "ARES-GOOD" => {
                refusal(422, "invalid_code")
            }
            "POST /v1/device/license/claim" if is_mac && body["replaceCurrent"] != true => {
                refusal(409, "conflict")
            }
            "POST /v1/device/license/claim" if is_mac => (204, Vec::new()),
            "POST /v1/license/devices" if is_user => {
                let key = STANDARD
                    .decode(body["publicKey"].as_str().unwrap())
                    .unwrap();
                self.public_key = Some(key.try_into().unwrap());
                self.name = body["name"].as_str().unwrap().to_owned();
                (
                    200,
                    json!({ "id": MAC, "name": "x" }).to_string().into_bytes(),
                )
            }
            "POST /v1/device-auth/challenge" => (200, br#"{"challenge":"c-1"}"#.to_vec()),
            "POST /v1/device-auth/token" if !self.has_signed(&body) => refusal(401, "unauthorized"),
            "POST /v1/device-auth/token" if self.is_removed => refusal(403, "forbidden"),
            "POST /v1/device-auth/token" => (200, br#"{"accessToken":"mac-token"}"#.to_vec()),
            "GET /v1/device/license" if is_mac => (200, signed(&self.license)),
            "GET /v1/device/app-settings" if is_mac => (200, signed(&self.settings)),
            "GET /v1/app-settings" => (200, signed(&self.settings)),
            "GET /v1/device/events" if is_mac => (200, self.events.clone().into_bytes()),
            "GET /v1/device/skill-approvals" if is_mac => {
                let skill = |(checksum, users): &(String, u64)| {
                    let own = u64::from(self.approved.contains(checksum));
                    json!({ "checksum": checksum, "users": users + own })
                };
                let skills: Vec<Value> = self.others.iter().map(skill).collect();
                let list = json!({
                    "type": "ares-ai/skill-approvals/v1", "deviceId": MAC, "minimum": 5,
                    "skills": skills, "issuedAt": "2026-12-25T10:00:00Z"
                });
                (200, signed(&list))
            }
            "POST /v1/device/skill-approvals" if is_mac => {
                let list = |name: &str| -> Vec<String> {
                    serde_json::from_value(body[name].clone()).unwrap_or_default()
                };
                let withdrawn = list("withdrawn");
                self.approved.retain(|one| !withdrawn.contains(one));
                self.approved.extend(list("approved"));
                (204, Vec::new())
            }
            "POST /v1/device/state" if is_mac => {
                self.name = body["name"].as_str().unwrap().to_owned();
                (204, Vec::new())
            }
            "POST /v1/device/pong" if self.refuses_pongs => refusal(503, "service_unavailable"),
            "POST /v1/device/pong" if is_mac && body["appVersion"] == env!("CARGO_PKG_VERSION") => {
                (204, Vec::new())
            }
            "GET /v1/device/update" if is_mac => {
                let offer = json!({ "update": self.update });
                (200, offer.to_string().into_bytes())
            }
            "GET /v1/device/update/archive" if is_mac => (200, self.archive.clone()),
            "POST /v1/device/update/failure" if is_mac => {
                self.update_failure = body["reason"].as_str().map(str::to_owned);
                self.update = Value::Null;
                (204, Vec::new())
            }
            "DELETE /v1/device" if is_mac => (204, Vec::new()),
            _ => refusal(401, "unauthorized"),
        }
    }

    fn has_signed(&self, body: &Value) -> bool {
        let key = VerifyingKey::from_bytes(&self.public_key.unwrap()).unwrap();
        let signature = STANDARD
            .decode(body["signature"].as_str().unwrap())
            .unwrap();
        let signature = Signature::from_slice(&signature).unwrap();
        let message = format!("ares-ai/device-auth/v1\n{MAC}\nc-1");
        let is_right = key.verify_strict(message.as_bytes(), &signature).is_ok();
        is_right && body["deviceId"] == MAC && body["challenge"] == "c-1"
    }
}

/// One page of the list, as the service writes it.
pub fn ratings(from: i64, to: i64, more: bool, entries: Value) -> Value {
    json!({
        "type": "ares-ai/ratings/v1", "deviceId": MAC, "from": from, "to": to, "more": more,
        "entries": entries, "issuedAt": "2026-12-25T10:00:00Z"
    })
}

fn refusal(status: u16, error: &str) -> (u16, Vec<u8>) {
    let body = json!({ "error": error, "message": "x" });
    (status, body.to_string().into_bytes())
}

/// Signs with the test key.
fn signed(payload: &Value) -> Vec<u8> {
    let payload = payload.to_string();
    let signature = SigningKey::from_bytes(&[7; 32]).sign(payload.as_bytes());
    let signature = STANDARD.encode(signature.to_bytes());
    let id = "fe812c12f3ab4ce6";
    let document = json!({ "payload": payload, "signature": signature, "keyId": id });
    document.to_string().into_bytes()
}
