//! What one session has sent, and the texts of it.

use std::io;

use serde::Serialize;

use super::hidden::{Text, shown, without_values};
use super::reading::{Reading, Sent, SentKind};
use super::{claude, conversations, read};
use crate::apps::AppId;
use crate::hook;
use crate::policy::Places;

/// A long conversation has hundreds of megabytes, so only its end is read.
const DETAIL_BYTES: u64 = 16 * 1024 * 1024;
const HELPER_BYTES: u64 = 2 * 1024 * 1024;
const MAX_HELPERS: usize = 8;
const MAX_ITEMS: usize = 300;
/// A longer text is shown, but not searched for sensitive data.
const MAX_CHECKED: usize = 512 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub(super) id: String,
    at: u64,
    pub(super) kind: SentKind,
    pub(super) name: String,
    tool: String,
    /// It went to an agent that helps the main one.
    pub(super) helper: bool,
    pub(super) bytes: usize,
    pub(super) images: usize,
    /// What the provider has received, without the values.
    pub(super) found: Vec<String>,
    /// How many values Ares AI has hidden in it.
    pub(super) hidden: usize,
    is_checked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Items {
    /// The newest first.
    pub(super) items: Vec<Item>,
    /// There is more, which isn't shown.
    is_part: bool,
}

/// `None` when the conversation is gone, or has not started.
pub fn items(places: &Places, app: AppId, id: &str) -> io::Result<Option<Items>> {
    let Some(reading) = whole(places, app, id)? else {
        return Ok(None);
    };
    let items = reading.sent.iter().rev().take(MAX_ITEMS);
    Ok(Some(Items {
        items: items.map(item).collect(),
        is_part: reading.is_part || reading.sent.len() > MAX_ITEMS,
    }))
}

pub fn text(places: &Places, app: AppId, id: &str, item: &str) -> io::Result<Option<Text>> {
    let reading = whole(places, app, id)?;
    let sent = reading.and_then(|reading| reading.sent.into_iter().find(|sent| sent.id == item));
    Ok(sent.map(|sent| shown(&sent.text)))
}

/// A conversation with what its helpers have sent too, in order of time.
fn whole(places: &Places, app: AppId, id: &str) -> io::Result<Option<Reading>> {
    // The path comes from the list, never from the ID that the interface sends.
    let mut files = conversations(places);
    let Some(file) = files.find(|file| file.app == app && file.id == id) else {
        return Ok(None);
    };
    let mut reading = read(app, &file.path, DETAIL_BYTES)?;
    if app == AppId::Claude {
        for path in claude::helpers(&file.path, MAX_HELPERS) {
            let helper = read(app, &path, HELPER_BYTES)?;
            reading.is_part |= helper.is_part;
            reading
                .sent
                .extend(helper.sent.into_iter().map(|sent| Sent {
                    helper: true,
                    ..sent
                }));
        }
    }
    reading.sent.sort_by_key(|sent| sent.at);
    Ok(Some(reading))
}

fn item(sent: &Sent) -> Item {
    let is_checked = sent.text.len() <= MAX_CHECKED;
    Item {
        id: sent.id.clone(),
        at: sent.at,
        kind: sent.kind,
        name: without_values(&sent.name),
        tool: sent.tool.clone(),
        helper: sent.helper,
        bytes: sent.text.len(),
        images: sent.images,
        found: match is_checked {
            true => labels(&sent.text),
            false => Vec::new(),
        },
        hidden: hook::count_masks(&sent.text),
        is_checked,
    }
}

/// What kinds of values are in a text, each once.
fn labels(text: &str) -> Vec<String> {
    let mut labels = Vec::new();
    for location in ares_detect::locate(text) {
        let label = location.finding(text).label;
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
}
