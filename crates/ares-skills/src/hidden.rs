/// The flags of England, Scotland and Wales. They are spelled with tag characters.
const TAG_FLAGS: [&str; 3] = [
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0077}\u{E006C}\u{E0073}\u{E007F}",
];

/// Returns the places of characters that a reader can't see but an AI can.
pub(crate) fn find(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    if text.is_ascii() {
        return found;
    }
    let mut chars = text.char_indices().peekable();
    let mut before = None;
    let mut flag_end = 0;
    while let Some((at, c)) = chars.next() {
        let after = chars.peek().map(|(_, c)| *c);
        if c == '\u{1F3F4}' {
            let flags = TAG_FLAGS.iter();
            let mut flags = flags.filter(|flag| text[at..].starts_with(**flag));
            flag_end = flags.next().map_or(0, |flag| at + flag.len());
        }
        if at >= flag_end && is_hidden(c, at, before, after) {
            found.push(at);
        }
        before = Some(c);
    }
    found
}

fn is_hidden(c: char, at: usize, before: Option<char>, after: Option<char>) -> bool {
    let near = |test: fn(char) -> bool| before.is_some_and(test) || after.is_some_and(test);
    match c {
        '\u{FEFF}' => at > 0,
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

/// Characters that an excerpt shows as a mark.
pub(crate) fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{180E}'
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
