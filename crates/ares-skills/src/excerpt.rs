use crate::finding::Finding;
use crate::hidden::is_invisible;

const MAX_LEN: usize = 200;
const LEAD: usize = 40;

/// The line of a finding, with marks such as `⟨U+200B⟩` for characters that can't be seen.
pub fn excerpt(text: &str, finding: &Finding) -> Option<String> {
    let index = finding.line?.checked_sub(1)?;
    let line = text.lines().nth(index as usize)?;
    let start = (finding.column as usize).saturating_sub(LEAD);
    let mut shown = String::new();
    let mut len = 0;
    for c in line.chars().skip(start) {
        let part = match c {
            '\t' => " ".to_owned(),
            _ if c.is_control() || is_invisible(c) => format!("⟨U+{:04X}⟩", u32::from(c)),
            _ => c.to_string(),
        };
        len += part.chars().count();
        if len > MAX_LEN {
            break;
        }
        shown.push_str(&part);
    }
    Some(shown.trim().to_owned())
}
