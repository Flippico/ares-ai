//! Shows a text without the sensitive values in it.

use serde::Serialize;

pub(super) const MAX_SHOWN: usize = 20_000;

/// A piece of a text. With a label, it stands for a value that is not shown.
#[derive(Debug, Serialize)]
pub struct Piece {
    pub(super) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub(super) pieces: Vec<Piece>,
    pub(super) is_cut: bool,
}

/// The start of a text, with a short stand-in for each value that was found.
pub(super) fn shown(text: &str) -> Text {
    let end = text.char_indices().nth(MAX_SHOWN).map(|(end, _)| end);
    // Looks further, so that a value at the end isn't shown in part. Some are only known by their
    // end, and a token can be long, but it has no spaces.
    let mut looked = text.char_indices().skip(MAX_SHOWN + 5_000);
    let looked = looked.find(|(_, c)| c.is_whitespace());
    let looked = &text[..looked.map_or(text.len(), |(end, _)| end)];
    let end = end.unwrap_or(text.len());
    let mut pieces = Vec::new();
    let mut from = 0;
    for location in ares_detect::locate(looked) {
        if location.span.start >= end {
            break;
        }
        let finding = location.finding(looked);
        pieces.push(plain(&looked[from..location.span.start]));
        pieces.push(Piece {
            text: finding.preview,
            label: Some(finding.label),
        });
        from = location.span.end;
    }
    pieces.push(plain(&looked[from.min(end)..end]));
    pieces.retain(|piece| !piece.text.is_empty());
    Text {
        pieces,
        is_cut: end < text.len(),
    }
}

pub(super) fn without_values(text: &str) -> String {
    let pieces = shown(text).pieces.into_iter();
    pieces.map(|piece| piece.text).collect()
}

fn plain(text: &str) -> Piece {
    Piece {
        text: text.to_owned(),
        label: None,
    }
}
