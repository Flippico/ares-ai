//! The list of the sessions that are open, or were used lately.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;

use super::hidden::without_values;
use super::process::Processes;
use super::reading::Reading;
use super::{Conversation, claude, conversations, copilot, gemini, read};
use crate::alerts;
use crate::apps::AppId;
use crate::policy::Places;

pub(super) const RECENT_MS: u64 = 24 * 60 * 60 * 1_000;
/// Without a better sign, a conversation that changed just now is at work.
const WORKING_MS: u64 = 60_000;
/// Enough for the title, the model and the size of the last request.
const GLANCE_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Working,
    /// Waits for an answer of the user.
    Waiting,
    Open,
    /// Closed, or the tool doesn't say whether it is still open.
    Recent,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub(super) app: AppId,
    pub(super) id: String,
    /// The ID that the alerts have.
    pub(super) session_id: String,
    pub(super) state: State,
    pub(super) title: Option<String>,
    pub(super) folder: Option<String>,
    pub(super) provider: String,
    pub(super) model: Option<String>,
    /// How much the last request sent, with the whole conversation so far.
    pub(super) tokens: Option<u64>,
    last: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sessions {
    pub(super) sessions: Vec<Session>,
    /// The apps whose conversations Ares AI can't read.
    pub(super) unread: Vec<AppId>,
}

/// What a tool says itself about a session that is open now.
pub(super) struct Live {
    pub state: Option<State>,
    pub title: Option<String>,
    pub folder: Option<String>,
    pub since: u64,
}

/// A session that a tool lists as open. Its program may have ended without saying so.
pub(super) struct Opened {
    pub program: u32,
    pub id: String,
    pub live: Live,
}

/// What the list needs from a conversation, and the size and time of the file it was read from.
struct Glance {
    changed: u64,
    len: u64,
    reading: Reading,
}

/// Most conversations don't change between two looks at the list.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<PathBuf, Glance>>);

pub fn list(places: &Places, cache: &Cache) -> Sessions {
    list_with(places, cache, &Processes::current, alerts::now())
}

pub(super) fn list_with(
    places: &Places,
    cache: &Cache,
    processes: &dyn Fn(&[u32]) -> Processes,
    now: u64,
) -> Sessions {
    let mut live = running(AppId::Claude, claude::open(&places.claude), processes);
    let copilot = copilot::open(&places.copilot);
    live.extend(running(AppId::Copilot, copilot, processes));
    let mut glances = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
    let mut old = std::mem::take(&mut *glances);
    let mut sessions = Vec::new();
    for file in conversations(places) {
        let own = live.remove(&(file.app, file.id.clone()));
        if own.is_none() && now.saturating_sub(file.changed) > RECENT_MS {
            continue;
        }
        let known = old.remove(&file.path);
        let known = known.filter(|old| (old.changed, old.len) == (file.changed, file.len));
        let reading = known.map_or_else(|| glance(&file), |old| old.reading);
        sessions.push(session(&file, own, &reading, now));
        let glance = Glance {
            changed: file.changed,
            len: file.len,
            reading,
        };
        glances.insert(file.path, glance);
    }
    // Open, but nothing was sent yet.
    for ((app, id), own) in live {
        let file = Conversation {
            app,
            id,
            path: PathBuf::new(),
            changed: own.since,
            len: 0,
        };
        sessions.push(session(&file, Some(own), &Reading::new(app), now));
    }
    sessions.sort_by(|a, b| (a.state, b.last, &a.id).cmp(&(b.state, a.last, &b.id)));
    Sessions {
        sessions,
        unread: unread(places),
    }
}

/// The open sessions whose program still runs.
fn running(
    app: AppId,
    opened: impl Iterator<Item = Opened>,
    processes: &dyn Fn(&[u32]) -> Processes,
) -> HashMap<(AppId, String), Live> {
    let opened: Vec<Opened> = opened.collect();
    let programs: Vec<u32> = opened.iter().map(|opened| opened.program).collect();
    let running = processes(&programs);
    let open = opened.into_iter();
    let open = open.filter(|opened| running.has(opened.program, opened.live.since));
    open.map(|opened| ((app, opened.id), opened.live)).collect()
}

fn unread(places: &Places) -> Vec<AppId> {
    let unread = [
        (AppId::Kimi, &places.kimi),
        (AppId::Opencode, &places.opencode),
    ];
    let unread = unread.into_iter().filter(|(_, folder)| folder.is_dir());
    unread.map(|(app, _)| app).collect()
}

fn session(file: &Conversation, live: Option<Live>, reading: &Reading, now: u64) -> Session {
    let is_fresh = file.len > 0 && now.saturating_sub(file.changed) < WORKING_MS;
    let state = match &live {
        Some(Live {
            state: Some(state), ..
        }) => *state,
        _ if is_fresh => State::Working,
        Some(_) => State::Open,
        None => State::Recent,
    };
    let (title, folder) = live.map_or((None, None), |live| (live.title, live.folder));
    let title = title.or_else(|| reading.title.clone());
    Session {
        app: file.app,
        id: file.id.clone(),
        session_id: reading.session.clone().unwrap_or_else(|| file.id.clone()),
        state,
        title: title.map(|title| without_values(&title)),
        folder: folder.or_else(|| reading.folder.clone()),
        provider: provider(file.app, reading.provider.as_deref()),
        model: reading.model.clone(),
        tokens: reading.tokens,
        last: file.changed,
    }
}

fn provider(app: AppId, named: Option<&str>) -> String {
    let own = app.provider().unwrap_or_default();
    match named {
        None | Some("anthropic" | "openai" | "unrecorded" | "") => own.to_owned(),
        Some(other) => other.to_owned(),
    }
}

fn glance(file: &Conversation) -> Reading {
    let reading = read(file.app, &file.path, GLANCE_BYTES);
    let mut reading = reading.unwrap_or_else(|_| Reading::new(file.app));
    // Only the list is kept in memory, never what was sent.
    reading.sent = Vec::new();
    match file.app {
        AppId::Copilot => copilot::complete(&file.path, &mut reading),
        AppId::Gemini => gemini::complete(&file.path, &mut reading),
        _ => {}
    }
    reading
}
