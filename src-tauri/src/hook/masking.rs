use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use aho_corasick::{AhoCorasick, MatchKind};
use ares_detect::{Finding, Location};
use serde_json::{Map, Value};

const MIN_TEXT_LEN: usize = 8;
const MIN_KNOWN_LEN: usize = 8;
const MIN_KEY_LINE_LEN: usize = 24;
const KEY_START: &str = "-----BEGIN ";

type Edit<'e> = dyn FnMut(&str) -> Option<String> + 'e;

/// The mask of each value to hide.
pub type Masks<'v> = BTreeMap<&'v str, String>;

pub struct Secret {
    pub finding: Finding,
    pub value: String,
}

pub struct Found {
    /// Each value once, the most severe first.
    pub secrets: Vec<Secret>,
    locations: Vec<Vec<Location>>,
}

/// Searches every string of a tool's result. The result itself stays the same.
pub fn find(response: &mut Value) -> Found {
    let mut secrets = Vec::new();
    let mut seen = HashSet::new();
    let mut all_locations = Vec::new();
    edit_texts(response, &mut |text| {
        let locations = match text.len() {
            0..MIN_TEXT_LEN => Vec::new(),
            _ => ares_detect::locate(text),
        };
        for location in &locations {
            let value = location.value(text).to_owned();
            if seen.insert((location.kind.is_credential(), value.clone())) {
                let finding = location.finding(text);
                secrets.push(Secret { finding, value });
            }
        }
        all_locations.push(locations);
        None
    });
    secrets.sort_by_key(|secret| Reverse(secret.finding.severity));
    Found {
        secrets,
        locations: all_locations,
    }
}

/// Replaces the values in the response that `found` comes from. Every text keeps its number of
/// lines, because the results of some tools carry line counts.
pub fn hide(response: &mut Value, found: &Found, masks: &Masks<'_>) {
    let known = Known::new(masks);
    let mut all_locations = found.locations.iter();
    edit_texts(response, &mut |text| {
        let locations = all_locations.next().map(Vec::as_slice);
        let located = locations.unwrap_or_default().iter().filter_map(|location| {
            let mask = masks.get(location.value(text))?;
            Some((location.span.clone(), mask.as_str()))
        });
        let spans = located.chain(known.find(text)).collect();
        replace(text, spans)
    });
}

/// Finds the values again where the text around them gives no hint, such as a password that is
/// repeated without its name, or a part of a private key in a diff.
struct Known<'m> {
    search: Option<AhoCorasick>,
    masks: Vec<&'m str>,
}

impl<'m> Known<'m> {
    fn new(values: &'m Masks<'_>) -> Self {
        let mut patterns = Vec::new();
        let mut masks = Vec::new();
        for (value, mask) in values {
            let whole = Some(*value).filter(|value| value.len() >= MIN_KNOWN_LEN);
            for pattern in whole.into_iter().chain(key_lines(value)) {
                patterns.push(pattern);
                masks.push(mask.as_str());
            }
        }
        let mut builder = AhoCorasick::builder();
        builder.match_kind(MatchKind::LeftmostLongest);
        let search = builder.build(patterns).ok();
        Self { search, masks }
    }

    fn find(&self, text: &str) -> Vec<(Range<usize>, &'m str)> {
        let Some(search) = &self.search else {
            return Vec::new();
        };
        let matches = search.find_iter(text);
        matches
            .map(|found| (found.range(), self.masks[found.pattern().as_usize()]))
            .collect()
    }
}

fn key_lines(value: &str) -> impl Iterator<Item = &str> {
    let key = value.starts_with(KEY_START).then_some(value);
    let is_base64 = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=');
    key.into_iter().flat_map(move |key| {
        let runs = key.split(move |c: char| !is_base64(c));
        runs.filter(|run| run.len() >= MIN_KEY_LINE_LEN)
    })
}

fn replace(text: &str, mut spans: Vec<(Range<usize>, &str)>) -> Option<String> {
    if spans.is_empty() {
        return None;
    }
    spans.sort_by_key(|(span, _)| (span.start, Reverse(span.end)));
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (span, mask) in spans {
        if span.start >= at {
            out.push_str(&text[at..span.start]);
            out.push_str(mask);
            at = span.start;
        }
        if span.end > at {
            let line_ends = text[at..span.end].matches('\n');
            out.extend(line_ends);
            at = span.end;
        }
    }
    out.push_str(&text[at..]);
    Some(out)
}

/// Calls `edit` with every text in a fixed order, and stores what it returns.
fn edit_texts(value: &mut Value, edit: &mut Edit<'_>) {
    match value {
        Value::String(text) => {
            if let Some(edited) = edit(text) {
                *text = edited;
            }
        }
        Value::Array(items) => {
            if items.iter().all(Value::is_string) {
                edit_lines(items, edit);
            } else {
                for item in items {
                    edit_texts(item, edit);
                }
            }
        }
        Value::Object(fields) => {
            let is_media = is_media(fields);
            for (key, item) in fields.iter_mut() {
                if !is_binary(key, item, is_media) {
                    edit_texts(item, edit);
                }
            }
        }
        _ => {}
    }
}

/// Treats a list of strings as the lines of one text, so that a private key in a diff is found.
fn edit_lines(items: &mut [Value], edit: &mut Edit<'_>) {
    let lines: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
    let marker_len = usize::from(is_diff(&lines));
    let bodies: Vec<&str> = lines
        .iter()
        .map(|line| line.get(marker_len..).unwrap_or_default())
        .collect();
    let Some(edited) = edit(&bodies.join("\n")) else {
        return;
    };
    let mut parts = edited.split('\n');
    for item in items {
        let Value::String(line) = item else {
            continue;
        };
        let count = line.matches('\n').count() + 1;
        let body: Vec<&str> = parts.by_ref().take(count).collect();
        let marker = line.get(..marker_len).unwrap_or_default();
        *line = format!("{marker}{}", body.join("\n"));
    }
}

fn is_diff(lines: &[&str]) -> bool {
    let is_marked = |line: &str| line.starts_with([' ', '+', '-', '\\']);
    let mut lines = lines.iter().filter(|line| !line.is_empty());
    lines.all(|line| is_marked(line) && !line.starts_with(KEY_START))
}

fn is_media(fields: &Map<String, Value>) -> bool {
    let kind = fields.get("type").and_then(Value::as_str);
    let is_image = fields.get("isImage").and_then(Value::as_bool);
    is_image == Some(true) || matches!(kind, Some("image" | "audio" | "base64"))
}

/// Skips images and other files, but only if the content really is encoded.
fn is_binary(key: &str, item: &Value, is_media: bool) -> bool {
    let may_be_binary = match key {
        "base64" | "blob" | "image_data" => true,
        "data" | "stdout" => is_media,
        _ => false,
    };
    may_be_binary && item.as_str().is_some_and(is_encoded)
}

fn is_encoded(text: &str) -> bool {
    let data_url = text.strip_prefix("data:");
    let encoded = data_url.and_then(|rest| rest.split_once(";base64,"));
    let body = encoded.map_or(text, |(_, body)| body);
    let is_valid = |b: u8| b.is_ascii_alphanumeric() || b"+/=\r\n".contains(&b);
    body.bytes().all(is_valid)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const BODY: &str = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";

    fn github_token() -> String {
        format!("ghp_{BODY}")
    }

    fn pem_lines() -> [String; 4] {
        let title = "RSA PRIVATE KEY";
        let reversed: String = BODY.chars().rev().collect();
        let begin = format!("-----BEGIN {title}-----");
        let end = format!("-----END {title}-----");
        [begin, BODY.to_owned(), reversed, end]
    }

    fn hidden(mut response: Value) -> Value {
        let before = response.clone();
        let found = find(&mut response);
        assert_eq!(response, before);
        let secrets = found.secrets.iter().enumerate();
        let masks = secrets
            .map(|(at, secret)| (secret.value.as_str(), format!("<{at}>")))
            .collect();
        hide(&mut response, &found, &masks);
        response
    }

    #[test]
    fn changes_only_the_strings_with_values() {
        let token = github_token();
        let response = json!({
            "stdout": format!("a {token}\nb {token}"),
            "stderr": "",
            "interrupted": false,
            "ratio": 0.1,
            "none": null,
            "nested": [{ "text": token }, 5]
        });
        let expected = json!({
            "stdout": "a <0>\nb <0>",
            "stderr": "",
            "interrupted": false,
            "ratio": 0.1,
            "none": null,
            "nested": [{ "text": "<0>" }, 5]
        });
        let actual = hidden(response);
        assert_eq!(actual, expected);
        assert_eq!(actual.to_string(), expected.to_string());
    }

    #[test]
    fn a_private_key_keeps_its_lines() {
        let content = format!("before\n{}\nafter\n", pem_lines().join("\n"));
        assert_eq!(hidden(json!(content)), "before\n<0>\n\n\n\nafter\n");
    }

    #[test]
    fn finds_a_private_key_across_the_lines_of_a_diff() {
        let [begin, first, second, end] = pem_lines();
        let lines = json!([
            " # key",
            format!(" {begin}"),
            format!("-{first}"),
            format!("+{second}"),
            format!(" {end}"),
            "\\ No newline at end of file"
        ]);
        let expected = json!([
            " # key",
            " <0>",
            "-",
            "+",
            " ",
            "\\ No newline at end of file"
        ]);
        assert_eq!(hidden(lines), expected);
    }

    #[test]
    fn a_private_key_in_a_list_is_not_a_diff() {
        let key = pem_lines().join("\n");
        assert_eq!(hidden(json!([key])), json!(["<0>\n\n\n"]));
        assert_eq!(hidden(json!(pem_lines())), json!(["<0>", "", "", ""]));
    }

    #[test]
    fn finds_a_part_of_a_key_that_is_elsewhere_in_the_result() {
        let [_, first, ..] = pem_lines();
        let response = json!({
            "originalFile": pem_lines().join("\n"),
            "structuredPatch": [{ "lines": [format!("-{first}"), "+x"] }]
        });
        let actual = hidden(response);
        assert_eq!(actual["structuredPatch"][0]["lines"], json!(["-<0>", "+x"]));
    }

    #[test]
    fn finds_a_password_repeated_without_its_name() {
        let response = json!({ "stdout": "password=Xk29!fQz", "stderr": "bad login: Xk29!fQz" });
        let expected = json!({ "stdout": "password=<0>", "stderr": "bad login: <0>" });
        assert_eq!(hidden(response), expected);
    }

    #[test]
    fn a_short_url_password_is_hidden_only_in_place() {
        let text = "https://bob:k9Zt4q@host.dev and k9Zt4q";
        assert_eq!(hidden(json!(text)), "https://bob:<0>@host.dev and k9Zt4q");
    }

    #[test]
    fn lists_with_line_breaks_keep_their_items() {
        let token = github_token();
        let list = json!([format!("a\n{token}\nb"), "", token, "c"]);
        assert_eq!(hidden(list), json!(["a\n<0>\nb", "", "<0>", "c"]));
    }

    #[test]
    fn leaves_encoded_images_alone() {
        let pixels = format!("{}/AKIA{}/", "iVBORw0KGgo", "Q3EGR7ZL4MNX8WPT");
        let url = format!("data:image/png;base64,{pixels}");
        for response in [
            json!({ "type": "image", "file": { "base64": pixels, "type": "image/png" } }),
            json!([{ "type": "image", "data": pixels, "mimeType": "image/png" }]),
            json!({ "source": { "type": "base64", "data": pixels } }),
            json!({ "stdout": url, "stderr": "", "isImage": true }),
        ] {
            assert_eq!(hidden(response.clone()), response);
        }
        assert_ne!(hidden(json!({ "text": pixels })), json!({ "text": pixels }));
    }

    #[test]
    fn plain_text_in_an_image_field_is_checked() {
        let response = json!({ "type": "image", "data": github_token() });
        assert_eq!(hidden(response)["data"], "<0>");
    }

    #[test]
    fn overlapping_spans_leave_nothing_behind() {
        let spans = vec![(4..8, "<b>"), (2..6, "<a>"), (2..4, "<c>")];
        assert_eq!(replace("0123\n56789", spans).unwrap(), "01<a>\n89");
    }
}
