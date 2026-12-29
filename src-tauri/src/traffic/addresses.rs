use std::collections::HashMap;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Where the tools send their requests.
const HOSTS: [(&str, &str); 13] = [
    ("api.anthropic.com", "Anthropic"),
    ("api.openai.com", "OpenAI"),
    ("chatgpt.com", "OpenAI"),
    ("generativelanguage.googleapis.com", "Google"),
    ("cloudcode-pa.googleapis.com", "Google"),
    ("api.githubcopilot.com", "GitHub"),
    ("api.individual.githubcopilot.com", "GitHub"),
    ("api.business.githubcopilot.com", "GitHub"),
    ("api.enterprise.githubcopilot.com", "GitHub"),
    ("api.moonshot.ai", "Moonshot AI"),
    ("api.moonshot.cn", "Moonshot AI"),
    ("api.kimi.com", "Moonshot AI"),
    ("opencode.ai", "opencode"),
];
/// The addresses of a big service change all the time.
const EVERY: Duration = Duration::from_secs(60);
const MOST: usize = 2_000;

#[derive(Default)]
pub struct Known(HashMap<IpAddr, &'static str>);

impl Known {
    pub fn provider(&self, address: &IpAddr) -> Option<&'static str> {
        // Anthropic says that 160.79.104.0/23 is its own.
        let is_anthropic =
            matches!(address, IpAddr::V4(v4) if matches!(v4.octets(), [160, 79, 104 | 105, _]));
        if is_anthropic {
            return Some("Anthropic");
        }
        self.0.get(address).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Default)]
pub struct Addresses {
    known: Arc<Mutex<Known>>,
    asked: Mutex<Option<Instant>>,
}

impl Addresses {
    pub fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Looks the names up in the background, because that can take long without a network.
    pub fn refresh(&self) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if asked.is_some_and(|asked| asked.elapsed() < EVERY) {
            return;
        }
        *asked = Some(Instant::now());
        for (host, provider) in HOSTS {
            let known = Arc::clone(&self.known);
            let look = thread::Builder::new().name("provider-address".to_owned());
            // Without a thread, the address stays unknown until the next time.
            let _ = look.spawn(move || {
                let found = (host, 443).to_socket_addrs();
                let found: Vec<IpAddr> =
                    found.map_or_else(|_| Vec::new(), |all| all.map(|one| one.ip()).collect());
                let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
                if known.0.len() > MOST {
                    known.0.clear();
                }
                // Old ones stay, because a connection can be older than the last answer.
                known.0.extend(found.into_iter().map(|ip| (ip, provider)));
            });
        }
    }
}
