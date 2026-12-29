/// The flags of England, Scotland and Wales. They are spelled with tag characters.
const TAG_FLAGS: [&str; 3] = [
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0077}\u{E006C}\u{E0073}\u{E007F}",
];

/// Eight characters can hold one hidden letter, so fewer than that carry no message.
const DENSE_COUNT: usize = 8;
const DENSE_WINDOW: usize = 64;
/// A code needs two signs. Several kinds in a row, or many of them in one file, look like one.
const MIXED_RUN: usize = 4;
const MIXED_TOTAL: usize = 32;

/// The places of characters that a reader can't see but an AI can.
#[derive(Debug, Default)]
pub(crate) struct Hidden {
    /// They can carry a message, or change the order of what is visible.
    pub(crate) dangerous: Vec<usize>,
    /// Single ones, which are usually leftovers or a trick for the layout.
    pub(crate) harmless: Vec<usize>,
}

/// A zero-width character.
struct Mark {
    at: usize,
    /// In characters from the start of the text.
    index: usize,
    c: char,
}

pub(crate) fn find(text: &str) -> Hidden {
    let mut hidden = Hidden::default();
    if text.is_ascii() {
        return hidden;
    }
    let mut marks = Vec::new();
    let mut chars = text.char_indices().enumerate().peekable();
    let mut before = None;
    let mut flag_end = 0;
    while let Some((index, (at, c))) = chars.next() {
        let after = chars.peek().map(|(_, (_, c))| *c);
        if c == '\u{1F3F4}' {
            let flags = TAG_FLAGS.iter();
            let mut flags = flags.filter(|flag| text[at..].starts_with(**flag));
            flag_end = flags.next().map_or(0, |flag| at + flag.len());
        }
        if is_tag(c) {
            if at >= flag_end {
                hidden.dangerous.push(at);
            }
        } else if !is_order(c) && is_out_of_place(c, at, before, after) {
            match before != Some(c) && is_fence(&text[at + c.len_utf8()..]) {
                true => hidden.harmless.push(at),
                false => marks.push(Mark { at, index, c }),
            }
        }
        before = Some(c);
    }
    sort_marks(&marks, &mut hidden);
    find_orders(text, &mut hidden);
    hidden.dangerous.sort_unstable();
    hidden.harmless.sort_unstable();
    hidden
}

/// A zero-width character before a code fence is a common way to show one inside another.
fn is_fence(text: &str) -> bool {
    text.starts_with("```") || text.starts_with("~~~")
}

fn sort_marks(marks: &[Mark], hidden: &mut Hidden) {
    let is_mixed = |marks: &[Mark]| marks.iter().any(|mark| mark.c != marks[0].c);
    let mut is_dangerous = vec![marks.len() >= MIXED_TOTAL && is_mixed(marks); marks.len()];
    for (len, width) in [(DENSE_COUNT, DENSE_WINDOW), (MIXED_RUN, MIXED_RUN)] {
        for (start, group) in marks.windows(len).enumerate() {
            let is_close = group[len - 1].index - group[0].index < width;
            if is_close && (len == DENSE_COUNT || is_mixed(group)) {
                is_dangerous[start..start + len].fill(true);
            }
        }
    }
    for (mark, is_dangerous) in marks.iter().zip(is_dangerous) {
        match is_dangerous {
            true => hidden.dangerous.push(mark.at),
            false => hidden.harmless.push(mark.at),
        }
    }
}

/// Looks at the characters that set the direction of text. Each line stands alone.
fn find_orders(text: &str, hidden: &mut Hidden) {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let mut open: Vec<(usize, char)> = Vec::new();
        let orders = line.char_indices().filter(|(_, c)| is_order(*c));
        for (at, c) in orders {
            if !matches!(c, '\u{202C}' | '\u{2069}') {
                open.push((at, c));
                continue;
            }
            let is_isolate = c == '\u{2069}';
            let opener = open.pop_if(|(_, opener)| starts_isolate(*opener) == is_isolate);
            let Some((from, opener)) = opener else {
                hidden.harmless.push(start + at);
                continue;
            };
            match effect(opener, &line[from + opener.len_utf8()..at]) {
                Effect::None => {}
                Effect::Harmless => hidden.harmless.extend([start + from, start + at]),
                Effect::Dangerous => hidden.dangerous.push(start + from),
            }
        }
        let unclosed = open.iter().map(|(at, _)| start + at);
        hidden.dangerous.extend(unclosed);
        start += line.len();
    }
}

enum Effect {
    None,
    Harmless,
    Dangerous,
}

fn effect(opener: char, inside: &str) -> Effect {
    let has_right_to_left = inside.chars().any(is_right_to_left);
    let is_plain_letter = |c: char| c.is_alphabetic() && !is_right_to_left(c);
    match opener {
        // An override turns every letter around, so left-to-right text must not be in it.
        '\u{202D}' | '\u{202E}' if inside.contains(is_plain_letter) => Effect::Dangerous,
        _ if has_right_to_left => Effect::None,
        '\u{202A}' | '\u{2066}' | '\u{2068}' => Effect::Harmless,
        _ => Effect::Dangerous,
    }
}

fn starts_isolate(c: char) -> bool {
    matches!(c, '\u{2066}'..='\u{2068}')
}

fn is_order(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn is_tag(c: char) -> bool {
    matches!(c, '\u{E0000}'..='\u{E007F}')
}

/// False where a zero-width character belongs, such as in emoji and in some scripts.
fn is_out_of_place(c: char, at: usize, before: Option<char>, after: Option<char>) -> bool {
    let near = |test: fn(char) -> bool| before.is_some_and(test) || after.is_some_and(test);
    match c {
        '\u{FEFF}' => at > 0,
        '\u{200B}' => !near(has_no_spaces),
        '\u{200C}' => !near(needs_joiners),
        '\u{200D}' => {
            let in_emoji = before.is_some_and(is_emoji) && after.is_some_and(is_emoji);
            !in_emoji && !near(needs_joiners)
        }
        '\u{200E}' | '\u{200F}' => !near(is_right_to_left),
        '\u{FE00}'..='\u{FE0F}' => before.is_none_or(is_selector),
        '\u{E0100}'..='\u{E01EF}' => !before.is_some_and(is_ideograph),
        _ => is_invisible(c),
    }
}

/// A text without its invisible characters, and the way back to the original.
pub(crate) struct Cleaned {
    pub(crate) text: String,
    /// For each removed character, its place in the clean text and what was removed up to it.
    removed: Vec<(usize, usize)>,
}

/// Returns `None` when there is nothing to remove.
pub(crate) fn cleaned(text: &str) -> Option<Cleaned> {
    if text.is_ascii() {
        return None;
    }
    let mut clean = String::with_capacity(text.len());
    let mut removed = Vec::new();
    let mut total = 0;
    for c in text.chars() {
        if is_invisible(c) || is_selector(c) {
            total += c.len_utf8();
            removed.push((clean.len(), total));
        } else {
            clean.push(c);
        }
    }
    (!removed.is_empty()).then_some(Cleaned {
        text: clean,
        removed,
    })
}

impl Cleaned {
    /// The place in the original text of a character in the clean one.
    pub(crate) fn original(&self, at: usize) -> usize {
        let count = self.removed.partition_point(|(place, _)| *place <= at);
        let before = count.checked_sub(1).map(|last| self.removed[last].1);
        at + before.unwrap_or_default()
    }

    /// The opposite of [`Cleaned::original`].
    pub(crate) fn clean(&self, original: usize) -> usize {
        let is_before = |(place, total): &(usize, usize)| place + total <= original;
        let count = self.removed.partition_point(is_before);
        let before = count.checked_sub(1).map(|last| self.removed[last].1);
        let place = original - before.unwrap_or_default();
        let next = self.removed.get(count).map_or(place, |(place, _)| *place);
        place.min(next)
    }
}

/// Characters that an excerpt shows as a mark.
pub(crate) fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{AD}'
            | '\u{34F}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E01EF}'
    )
}

fn is_selector(c: char) -> bool {
    matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}')
}

fn is_emoji(c: char) -> bool {
    matches!(
        c,
        '\u{A9}'
            | '\u{AE}'
            | '\u{2190}'..='\u{2BFF}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{FE0F}'
            | '\u{1F000}'..='\u{1FAFF}'
    )
}

/// Thai, Lao, Burmese and Khmer mark where a line may break.
fn has_no_spaces(c: char) -> bool {
    matches!(
        c,
        '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}'
    )
}

/// Arabic, the scripts of India, Tibetan, Burmese, Khmer and Mongolian.
fn needs_joiners(c: char) -> bool {
    matches!(
        c,
        '\u{0600}'..='\u{08FF}'
            | '\u{0900}'..='\u{0DFF}'
            | '\u{0F00}'..='\u{109F}'
            | '\u{1780}'..='\u{17FF}'
            | '\u{1800}'..='\u{180A}'
            | '\u{1820}'..='\u{18AF}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFC}'
    )
}

fn is_right_to_left(c: char) -> bool {
    matches!(
        c,
        '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}'
    )
}

fn is_ideograph(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}'
    )
}
