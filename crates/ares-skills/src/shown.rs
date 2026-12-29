use std::ops::Range;

/// A part of a Markdown text that shows something instead of saying it.
struct Span {
    range: Range<usize>,
    /// The words that introduce it.
    lead: Range<usize>,
}

/// The closed code blocks, inline code and quoted lines of a text, in order. A block that never
/// closes shows nothing, so that three backticks can't hide the rest of a text.
pub(crate) struct Shown(Vec<Span>);

impl Shown {
    pub(crate) fn find(text: &str) -> Self {
        let lines = lines(text);
        let mut spans = Vec::new();
        let mut lead = 0..0;
        let mut index = 0;
        // For backticks and tildes, the length of the shortest fence that nothing closed. No
        // later one that is as long can be closed, so the rest is not searched again.
        let mut unclosed = [usize::MAX; 2];
        while let Some(line) = lines.get(index) {
            let content = text[line.clone()].trim();
            if let Some(end) = block_end(text, &lines, index, &mut unclosed) {
                spans.push(Span {
                    range: line.start..lines[end].end,
                    lead: lead.clone(),
                });
                index = end + 1;
                continue;
            }
            if content.starts_with('>') {
                spans.push(Span {
                    range: line.clone(),
                    lead: lead.clone(),
                });
            } else if !content.is_empty() {
                inline(text, line, &mut spans);
                lead = line.clone();
            }
            index += 1;
        }
        Self(spans)
    }

    pub(crate) fn contains(&self, at: usize) -> bool {
        self.span(at).is_some()
    }

    /// The words before the part that holds this place.
    pub(crate) fn lead<'t>(&self, text: &'t str, at: usize) -> Option<&'t str> {
        self.span(at).map(|span| &text[span.lead.clone()])
    }

    /// True when the sentence goes on after the part that holds this place.
    pub(crate) fn is_followed(&self, text: &str, at: usize) -> bool {
        let end = self.span(at).map_or(text.len(), |span| span.range.end);
        let rest = text[end..].split('\n').next().unwrap_or_default();
        !text[..end].ends_with('\n') && rest.contains(char::is_alphabetic)
    }

    fn span(&self, at: usize) -> Option<&Span> {
        let index = self.0.partition_point(|span| span.range.end <= at);
        self.0.get(index).filter(|span| span.range.contains(&at))
    }
}

fn lines(text: &str) -> Vec<Range<usize>> {
    let mut start = 0;
    let lines = text.split_inclusive('\n').map(|line| {
        let range = start..start + line.len();
        start = range.end;
        range
    });
    lines.collect()
}

/// The line that closes the block that opens here.
fn block_end(
    text: &str,
    lines: &[Range<usize>],
    index: usize,
    unclosed: &mut [usize; 2],
) -> Option<usize> {
    let (sign, len) = fence(&text[lines[index].clone()])?;
    let shortest = &mut unclosed[usize::from(sign == '~')];
    if len >= *shortest {
        return None;
    }
    let mut rest = lines.iter().enumerate().skip(index + 1);
    let end = rest.find(|(_, line)| {
        let line = &text[(*line).clone()];
        let is_bare = line.trim().chars().all(|c| c == sign);
        is_bare && fence(line).is_some_and(|(_, own)| own >= len)
    });
    if end.is_none() {
        *shortest = len;
    }
    end.map(|(index, _)| index)
}

fn fence(line: &str) -> Option<(char, usize)> {
    let line = line.trim_start();
    let sign = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = line.chars().take_while(|c| *c == sign).count();
    (len >= 3).then_some((sign, len))
}

fn inline(text: &str, line: &Range<usize>, spans: &mut Vec<Span>) {
    let mut at = line.start;
    while let Some(open) = text[at..line.end].find('`') {
        let start = at + open;
        let len = ticks(&text[start..line.end]);
        let body = start + len;
        let Some(end) = closing(&text[body..line.end], len) else {
            at = body;
            continue;
        };
        at = body + end + len;
        spans.push(Span {
            range: start..at,
            lead: line.start..start,
        });
    }
}

fn ticks(text: &str) -> usize {
    text.bytes().take_while(|b| *b == b'`').count()
}

fn closing(text: &str, len: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(next) = text[at..].find('`') {
        let start = at + next;
        let own = ticks(&text[start..]);
        if own == len {
            return Some(start);
        }
        at = start + own;
    }
    None
}
