use std::io::{BufRead, BufReader, Read};

/// A longer line is not from our service.
const MAX_LINE: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// The license or the settings changed. Also sent after connecting.
    Changed,
    /// Only the list of known skills changed.
    Ratings,
    /// The service asks whether this app is still there.
    Ping,
    Removed,
}

/// Server-sent events until the connection ends for any reason.
pub(crate) struct Events {
    lines: BufReader<Box<dyn Read>>,
}

impl Events {
    pub(crate) fn new(body: impl Read + 'static) -> Self {
        Self {
            lines: BufReader::new(Box::new(body)),
        }
    }
}

impl Iterator for Events {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        loop {
            let mut line = Vec::new();
            let mut limited = self.lines.by_ref().take(MAX_LINE);
            let length = limited.read_until(b'\n', &mut line).ok()?;
            if length == 0 || line.last() != Some(&b'\n') {
                return None;
            }
            match line.trim_ascii() {
                b"event: changed" | b"event:changed" => return Some(Event::Changed),
                b"event: ratings" | b"event:ratings" => return Some(Event::Ratings),
                b"event: ping" | b"event:ping" => return Some(Event::Ping),
                b"event: removed" | b"event:removed" => return Some(Event::Removed),
                _ => {}
            }
        }
    }
}
