use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ares_license::{PublicKey, open_document, read_file, remove_file, replace_file};
use serde::Deserialize;
use url::Url;

use crate::Failure;

const FILE: &str = "app-settings.json";
const SETTINGS_TYPE: &str = "ares-ai/app-settings/v1";

/// When the app asks for a license key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeyPrompt {
    Never,
    #[default]
    Optional,
    Required,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Paywall {
    #[default]
    Off,
    OnLockedFeature,
    OnStartDismissible,
    OnStartRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub name: String,
    pub price_text: String,
    pub features: Vec<String>,
    #[serde(default)]
    pub highlighted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Text {
    pub title: Option<String>,
    pub description: Option<String>,
    pub button: Option<String>,
}

/// What the service decides about the paywall and the license key. Without settings, or with
/// values that this version doesn't know, nothing is asked and nothing is shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppSettings {
    pub key_prompt: KeyPrompt,
    pub paywall: Paywall,
    pub plans: Vec<Plan>,
    texts: BTreeMap<String, Text>,
    button_url: Option<String>,
    support_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    #[serde(rename = "type")]
    document_type: String,
    device_id: Option<String>,
    license_key_prompt: String,
    paywall: String,
    #[serde(default)]
    plans: Vec<Plan>,
    #[serde(default)]
    texts: BTreeMap<String, Text>,
    button_url: Option<String>,
    support_url: Option<String>,
    version: i64,
}

impl AppSettings {
    /// The texts for a language such as `pl` or `pt-BR`, else the English ones.
    pub fn text(&self, language: &str) -> Text {
        let short = language.split('-').next().unwrap_or_default();
        let names = [language, short, "en"];
        let found = names.iter().find_map(|name| self.texts.get(*name));
        found.cloned().unwrap_or_default()
    }

    /// The page where a license can be renewed. Only a page of `host` or below it.
    pub fn renew_address(&self, host: &str) -> Option<Url> {
        page(self.button_url.as_deref()?, host)
    }

    /// Where users get help: a page of `host`, or a mail address there.
    pub fn support_address(&self, host: &str) -> Option<Url> {
        let text = self.support_url.as_deref()?;
        page(text, host).or_else(|| mail(text, host))
    }
}

fn page(text: &str, host: &str) -> Option<Url> {
    let url = Url::parse(text).ok()?;
    let is_plain = url.username().is_empty() && url.password().is_none();
    let is_safe = url.scheme() == "https" && url.port().is_none() && is_plain;
    (is_safe && is_ours(url.host_str()?, host)).then_some(url)
}

/// Only the address. A link can also fill in recipients, texts and attachments.
fn mail(text: &str, host: &str) -> Option<Url> {
    let (name, own) = text.strip_prefix("mailto:")?.split_once('@')?;
    let is_named = |c: char| c.is_ascii_alphanumeric() || ".-_+".contains(c);
    let is_plain = !name.is_empty() && name.chars().all(is_named) && own.chars().all(is_named);
    match is_plain && is_ours(own, host) {
        true => Url::parse(text).ok(),
        false => None,
    }
}

/// `host` itself, or a domain below it.
fn is_ours(own: &str, host: &str) -> bool {
    let below = own.strip_suffix(host);
    below.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

impl From<Payload> for AppSettings {
    fn from(payload: Payload) -> Self {
        Self {
            key_prompt: match payload.license_key_prompt.as_str() {
                "never" => KeyPrompt::Never,
                "required" => KeyPrompt::Required,
                _ => KeyPrompt::Optional,
            },
            paywall: match payload.paywall.as_str() {
                "on_locked_feature" => Paywall::OnLockedFeature,
                "on_start_dismissible" => Paywall::OnStartDismissible,
                "on_start_required" => Paywall::OnStartRequired,
                _ => Paywall::Off,
            },
            plans: payload.plans,
            texts: payload.texts,
            button_url: payload.button_url,
            support_url: payload.support_url,
        }
    }
}

/// The settings on this Mac, exactly as the service signed them.
pub(crate) struct SettingsStore<'a> {
    pub dir: &'a Path,
    pub key: &'a PublicKey,
}

impl SettingsStore<'_> {
    /// `device_id` is `None` for the settings before sign-in. Older ones are left out.
    pub fn save(&self, document: &[u8], device_id: Option<&str>) -> Result<(), Failure> {
        let new = self.open(document, device_id).ok_or(Failure::Unreadable)?;
        let saved = self.saved(device_id);
        if saved.is_none_or(|saved| saved.version <= new.version) {
            replace_file(&self.path(), document)?;
        }
        Ok(())
    }

    pub fn load(&self, device_id: Option<&str>) -> AppSettings {
        self.saved(device_id).map(Into::into).unwrap_or_default()
    }

    pub fn forget(&self) -> Result<(), Failure> {
        Ok(remove_file(&self.path())?)
    }

    fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    fn saved(&self, device_id: Option<&str>) -> Option<Payload> {
        let document = read_file(&self.path()).ok()??;
        self.open(&document, device_id)
    }

    fn open(&self, document: &[u8], device_id: Option<&str>) -> Option<Payload> {
        let text = open_document(document, self.key).ok()?;
        let payload: Payload = serde_json::from_str(&text).ok()?;
        let is_right =
            payload.document_type == SETTINGS_TYPE && payload.device_id.as_deref() == device_id;
        is_right.then_some(payload)
    }
}
