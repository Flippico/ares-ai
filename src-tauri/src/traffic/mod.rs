//! How much the AI tools send to their providers right now. macOS counts the bytes of every
//! connection. What is in them is encrypted, and Ares AI doesn't look into it.

mod addresses;
mod connections;
mod programs;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::apps::AppId;
use crate::claude::store;
use addresses::Addresses;
use connections::Connection;
use programs::{Program, Programs};

/// After a longer pause, the bytes since then would look like a sudden rush.
const LONGEST_PAUSE: Duration = Duration::from_secs(5);

/// The connections of one session, or of one program, to one provider.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    app: AppId,
    /// `None` for an address that belongs to no provider that Ares AI knows.
    provider: Option<&'static str>,
    session: Option<String>,
    connections: usize,
    /// In bytes, since the last look.
    sent: u64,
    received: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    /// The time since the last look. `None` for the first one, which has nothing to compare with.
    millis: Option<u64>,
    lines: Vec<Line>,
    /// The addresses of the providers are not known yet.
    is_starting: bool,
}

/// In bytes per second.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    pub sent: u64,
    pub received: u64,
}

impl Now {
    /// The speed for each provider. `None` while it is not known yet.
    pub fn rates(&self) -> Option<BTreeMap<&'static str, Rate>> {
        let millis = self.millis.filter(|_| !self.is_starting)?.max(1);
        let mut sums: BTreeMap<_, Rate> = BTreeMap::new();
        for line in &self.lines {
            if let Some(provider) = line.provider {
                let sum = sums.entry(provider).or_default();
                sum.sent += line.sent;
                sum.received += line.received;
            }
        }
        for rate in sums.values_mut() {
            rate.sent = rate.sent * 1_000 / millis;
            rate.received = rate.received * 1_000 / millis;
        }
        Some(sums)
    }
}

/// Who looks. Each one needs the bytes since its own last look.
#[derive(Debug, Clone, Copy)]
pub enum Viewer {
    Window,
    Menu,
}

#[derive(Default)]
pub struct Traffic {
    addresses: Addresses,
    window: Mutex<Last>,
    menu: Mutex<Last>,
}

#[derive(Default)]
struct Last {
    at: Option<Instant>,
    /// Sent and received, for each connection.
    counts: HashMap<(u32, String), (u64, u64)>,
    programs: Programs,
}

impl Traffic {
    pub fn now(&self, viewer: Viewer, claude: &Path) -> std::io::Result<Now> {
        self.addresses.refresh();
        // Only one look at a time, so that no bytes are counted twice.
        let last = match viewer {
            Viewer::Window => &self.window,
            Viewer::Menu => &self.menu,
        };
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        let connections = connections::list()?;
        last.programs.learn(&connections);
        let known = self.addresses.known();
        let session = |id| session_of(claude, id);
        let provider = |address: &IpAddr| known.provider(address);
        let (millis, lines) = last.compare(connections, Instant::now(), &provider, &session);
        Ok(Now {
            millis,
            lines,
            is_starting: known.is_empty(),
        })
    }
}

impl Last {
    fn compare(
        &mut self,
        connections: Vec<Connection>,
        now: Instant,
        provider: &dyn Fn(&IpAddr) -> Option<&'static str>,
        session: &dyn Fn(u32) -> Option<String>,
    ) -> (Option<u64>, Vec<Line>) {
        let pause = self.at.map(|at| now.duration_since(at));
        let pause = pause.filter(|pause| *pause <= LONGEST_PAUSE);
        let old = std::mem::take(&mut self.counts);
        let mut lines: BTreeMap<_, Line> = BTreeMap::new();
        for connection in connections {
            let Connection {
                program,
                sent,
                received,
                ..
            } = connection;
            let provider = provider(&connection.address);
            let Some(app) = self.tool_of(program, provider) else {
                continue;
            };
            let key = (program, connection.name);
            // A connection that is new since the last look counts in full.
            let (sent_before, received_before) = old.get(&key).copied().unwrap_or_default();
            let line = lines
                .entry((app, provider, program))
                .or_insert_with(|| Line {
                    app,
                    provider,
                    session: session(program).filter(|_| app == AppId::Claude),
                    connections: 0,
                    sent: 0,
                    received: 0,
                });
            line.connections += 1;
            if pause.is_some() {
                line.sent += sent.saturating_sub(sent_before);
                line.received += received.saturating_sub(received_before);
            }
            self.counts.insert(key, (sent, received));
        }
        self.at = Some(now);
        let millis = pause.and_then(|pause| u64::try_from(pause.as_millis()).ok());
        (millis, lines.into_values().collect())
    }

    /// The tool whose traffic a connection of this program is.
    fn tool_of(&self, program: u32, provider: Option<&str>) -> Option<AppId> {
        match self.programs.get(program)? {
            Program::Tool(app) => Some(app),
            // An editor also has other connections, which say nothing about Copilot.
            Program::Editor if provider == Some("GitHub") => Some(AppId::Copilot),
            _ => None,
        }
    }
}

/// Claude Code names the session of each program that runs.
fn session_of(claude: &Path, program: u32) -> Option<String> {
    let session = store::read_session(&store::session_file(claude, program))?;
    Some(session["sessionId"].as_str()?.to_owned())
}
