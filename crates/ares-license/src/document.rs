use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::{LicenseKey, PublicKey};

const LICENSE_TYPE: &str = "ares-ai/license/v1";

/// A license whose signature is right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License {
    pub key: LicenseKey,
    pub state: State,
    pub plan: String,
    /// Names that this version doesn't know may be among them.
    pub features: Vec<String>,
    pub version: i64,
    /// Seconds since 1970, like the other times.
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub issued_at: i64,
    pub check_again_before: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Active,
    Suspended,
    Scheduled,
    Ended,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Invalid {
    #[error("the license can't be read")]
    Unreadable,
    #[error("the license was not signed by the service")]
    Signature,
    #[error("the license is for another Mac")]
    OtherMac,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signed {
    payload: String,
    signature: String,
    key_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    #[serde(rename = "type")]
    document_type: String,
    device_id: String,
    license_key: String,
    state: String,
    plan: String,
    features: Vec<String>,
    version: i64,
    starts_at: String,
    ends_at: Option<String>,
    issued_at: String,
    check_again_before: String,
}

/// The text inside any document of the service, once its signature is checked. The caller checks
/// its type and its Mac.
pub fn open_document(document: &[u8], key: &PublicKey) -> Result<String, Invalid> {
    let signed: Signed = serde_json::from_slice(document).map_err(|_| Invalid::Unreadable)?;
    let message = signed.payload.as_bytes();
    if signed.key_id != key.id() || !key.has_signed(message, &signed.signature) {
        return Err(Invalid::Signature);
    }
    Ok(signed.payload)
}

/// Reads a license exactly as the service sent it.
pub fn verify(document: &[u8], key: &PublicKey, device_id: &str) -> Result<License, Invalid> {
    let text = open_document(document, key)?;
    let payload: Payload = serde_json::from_str(&text).map_err(|_| Invalid::Unreadable)?;
    if payload.document_type != LICENSE_TYPE {
        return Err(Invalid::Unreadable);
    }
    if !payload.device_id.eq_ignore_ascii_case(device_id) {
        return Err(Invalid::OtherMac);
    }
    payload.into_license().ok_or(Invalid::Unreadable)
}

impl Payload {
    fn into_license(self) -> Option<License> {
        let ends_at = match self.ends_at {
            Some(text) => Some(seconds(&text)?),
            None => None,
        };
        Some(License {
            key: LicenseKey::new(self.license_key),
            state: state(&self.state),
            plan: self.plan,
            features: self.features,
            version: self.version,
            starts_at: seconds(&self.starts_at)?,
            ends_at,
            issued_at: seconds(&self.issued_at)?,
            check_again_before: seconds(&self.check_again_before)?,
        })
    }
}

fn state(name: &str) -> State {
    match name {
        "active" => State::Active,
        "suspended" => State::Suspended,
        "scheduled" => State::Scheduled,
        "expired" | "cancelled" | "replaced" => State::Ended,
        _ => State::Unknown,
    }
}

/// Seconds since 1970 for a time as the service writes it.
pub fn seconds(text: &str) -> Option<i64> {
    let time = OffsetDateTime::parse(text, &Rfc3339).ok()?;
    Some(time.unix_timestamp())
}
