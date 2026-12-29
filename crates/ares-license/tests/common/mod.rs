#![allow(dead_code)]

use ares_license::PublicKey;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub const MAC: &str = "00000000-0000-0000-0000-000000000003";

/// An example license, byte by byte as the service signs it. The test key is `[7; 32]`.
pub const PAYLOAD: &str = r#"{"type":"ares-ai/license/v1","licenseId":"00000000-0000-0000-0000-000000000001","licenseKey":"ARES-23456-789AC-DEFGH-JKMNP","accountId":"00000000-0000-0000-0000-000000000002","deviceId":"00000000-0000-0000-0000-000000000003","state":"active","plan":"Testing","features":["prompt_check"],"deviceLimit":3,"startsAt":"2026-12-01T00:00:00Z","endsAt":null,"version":4,"issuedAt":"2026-12-25T10:00:00Z","checkAgainBefore":"2027-01-24T10:00:00Z"}"#;
pub const SIGNATURE: &str =
    "RpYPKIsbUQMTMKNG+W/RV0JQ4kjMTxmoNa75IC8FD+jKSS2rMJI9s/xabtlpUawKvVsl7RuBJUKuh5uzup1FDw==";
pub const KEY_ID: &str = "fe812c12f3ab4ce6";
pub const PUBLIC_KEY: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";

pub fn key() -> PublicKey {
    PublicKey::from_base64(PUBLIC_KEY).unwrap()
}

pub fn example() -> Vec<u8> {
    outer(PAYLOAD, SIGNATURE, KEY_ID)
}

pub fn outer(payload: &str, signature: &str, key_id: &str) -> Vec<u8> {
    let document = json!({ "payload": payload, "signature": signature, "keyId": key_id });
    document.to_string().into_bytes()
}

/// The example with other values, signed with the same test key.
pub fn changed(changes: Value) -> Vec<u8> {
    let mut payload: Value = serde_json::from_str(PAYLOAD).unwrap();
    for (name, value) in changes.as_object().unwrap() {
        payload[name] = value.clone();
    }
    let payload = payload.to_string();
    let signature = SigningKey::from_bytes(&[7; 32]).sign(payload.as_bytes());
    outer(&payload, &STANDARD.encode(signature.to_bytes()), KEY_ID)
}

pub fn at(text: &str) -> i64 {
    let time = OffsetDateTime::parse(text, &Rfc3339).unwrap();
    time.unix_timestamp()
}
