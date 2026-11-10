//! A call that a model printed as words instead of making it. Some models (DeepSeek through a router, Qwen and others) say the markup of a tool
//! call in their answer, `<｜DSML｜function_calls> <｜DSML｜invoke name="bash"> ...`, and nothing runs: the person reads angle brackets and
//! bars as if they were prose. This reads that markup so that the answer can set it as what it is (a quiet block, shut, that opens to the raw
//! text: `code_blocks::Block::Call`) and never as paragraphs.
//!
//! The reading is tolerant of how the tags came out (a space after the `<`, spaces round the bars, a bar of either width, a second bar, the
//! `DSML` mark or none) and strict about where: only a line that BEGINS with the opening tag opens a call, so a sentence that names the markup,
//! a span of code, a quotation and a fence (which `code_blocks::blocks` reads first) are what they were.

/// The names of the tags that open a call, as they are read (see `tag_at`): the tag that ends it, and whether the name is a call's only with the
/// `DSML` mark (a bare `<calls>` is any word in angle brackets).
const OPENERS: &[(&str, &str, bool)] = &[
    ("function_calls", "function_calls", false),
    ("function_call", "function_call", false),
    ("tool_calls", "tool_calls", false),
    ("tool_call", "tool_call", false),
    ("tool_use", "tool_use", false),
    ("invoke", "invoke", false),
    ("calls", "calls", true),
    ("tool_calls_begin", "tool_calls_end", false),
    ("tool_call_begin", "tool_call_end", false),
];

/// The fewest characters (spaces taken out) that a line which has only begun to be said needs to be a call already: `<too` is one, `<t` may
/// still be a table. A shorter one is held back while it stands at the end of what is being said.
const LEAST_BEGUN: usize = 4;

/// What opened a printed call: the name of the tag that ends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Opener {
    closer: &'static str,
}

/// A tag as it was printed: whether it closes, its name (lower case, the `DSML` mark and the bars taken off, `\u{2581}` read as `_`), and
/// whether the mark was there.
struct Tag {
    closing: bool,
    name: String,
    marked: bool,
}

fn is_bar(ch: char) -> bool {
    matches!(ch, '|' | '\u{ff5c}')
}

/// What stands after the bars and spaces that begin `text`.
fn after_bars(text: &str) -> &str {
    text.trim_start_matches(|ch: char| is_bar(ch) || ch.is_whitespace())
}

/// The tag that begins at the first character of `text` that is not a space, which must be a `<`.
fn tag_at(text: &str) -> Option<Tag> {
    let rest = text.trim_start().strip_prefix('<')?.trim_start();
    let (closing, rest) = match rest.strip_prefix('/') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, rest),
    };
    let rest = after_bars(rest);
    let (marked, rest) = match rest.get(..4).filter(|head| head.eq_ignore_ascii_case("dsml")) {
        Some(_) => (true, after_bars(&rest[4..])),
        None => (false, rest),
    };
    let end = rest.find(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '\u{2581}'))).unwrap_or(rest.len());
    let name = rest[..end].replace('\u{2581}', "_").to_ascii_lowercase();
    // A tag ends in its `>` (or a bar, as the marked ones do), or goes on with what it says of itself (`invoke name="bash"`) after a space; a name
    // that something else is joined to (`<invoke.py>`) is no tag of a call.
    let ends = rest[end..].chars().next().is_none_or(|ch| ch == '>' || is_bar(ch) || ch.is_whitespace());
    (!name.is_empty() && ends).then_some(Tag { closing, name, marked })
}

/// Whether the line stands in far enough to be code in Markdown (four spaces or a tab), which is what it is and no call.
fn is_indented_code(line: &str) -> bool {
    let spaces = line.bytes().take_while(|byte| *byte == b' ').count();
    spaces >= 4 || line.as_bytes().get(spaces) == Some(&b'\t')
}

/// What a line opens, when it begins a printed call.
pub(super) fn opener(line: &str) -> Option<Opener> {
    if is_indented_code(line) {
        return None;
    }
    let tag = tag_at(line).filter(|tag| !tag.closing)?;
    OPENERS.iter().find(|(name, _, only_marked)| *name == tag.name && (tag.marked || !only_marked)).map(|(_, closer, _)| Opener { closer })
}

/// Whether the line holds the tag that ends the call that `opener` began: a closing tag of its name, anywhere in the line (a call may be said on
/// one line: `<tool_call>{...}</tool_call>`).
pub(super) fn closes(line: &str, opener: &Opener) -> bool {
    line.match_indices('<').any(|(at, _)| tag_at(&line[at..]).is_some_and(|tag| tag.closing && tag.name == opener.closer))
}

/// A line without its spaces, with one bar of one width where there were bars (`| |` and `||` are one) and in lower case, as `begun` reads it.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for ch in line.chars().filter(|ch| !ch.is_whitespace()) {
        let ch = if is_bar(ch) { '|' } else { ch };
        if ch != '|' || !out.ends_with('|') {
            out.push(ch);
        }
    }
    out.replace('\u{2581}', "_").to_ascii_lowercase()
}

/// What the last line of an answer that is still being said, a line that has no end yet, is of a printed call: the beginning of the tag that
/// opens one (`<|DS`, `<tool_ca`), or too little to say. The line that is a whole opening tag is `opener`'s.
pub(super) fn begun(line: &str) -> Begun {
    if is_indented_code(line) {
        return Begun::No;
    }
    let line = plain(line);
    let Some(rest) = line.strip_prefix('<') else { return Begun::No };
    if rest.is_empty() {
        return Begun::Maybe;
    }
    let possible = OPENERS.iter().any(|(name, _, only_marked)| (!only_marked && name.starts_with(rest)) || format!("|dsml|{name}").starts_with(rest));
    match (possible, line.len() >= LEAST_BEGUN) {
        (false, _) => Begun::No,
        (true, true) => Begun::Yes,
        (true, false) => Begun::Maybe,
    }
}

/// What the last, unfinished line of an answer is of a printed call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Begun {
    /// Not the beginning of one.
    No,
    /// Too short to be told from other words in angle brackets (`<`, `<|`, `<t`): held back, not drawn, until it is longer.
    Maybe,
    /// The beginning of one: it is set as one from now, so that it does not change from words to a block when it is whole.
    Yes,
}

/// A piece of an answer as `parts` cuts it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Words, to be read as Markdown: where they stand in the text.
    Words(std::ops::Range<usize>),
    /// A printed call: its lines, as they were printed.
    Call(String),
}

/// The text cut into the words and the printed calls in it, in order. A call is read first, out of the text, so that nothing which reads words
/// (the pipes of a table, the marks of a list or a quotation) touches it. It opens at a line that begins with its tag and ends at the line that
/// holds the tag that closes it, or at the end of the text, so a call that is still being said is one block from its first characters. What is in
/// a fence is not read for a call (an answer may show how one looks). The last line, when it has no end yet, is a call when it already begins one
/// (`begun`), and when it may or may not be one and `hold` is set (the answer is being written) it is left out of the parts: it is drawn when it is
/// longer, so that what is drawn does not change from words to a block under the reader's eyes.
pub(super) fn parts(text: &str, hold: bool) -> Vec<Part> {
    use super::code_blocks::{fence_close, fence_open};
    let mut out = Vec::new();
    // Where the words that are being gathered begin, where the line that is being read begins, and the fence that is open.
    let (mut words_from, mut at) = (0usize, 0usize);
    let mut fence: Option<String> = None;
    let mut words_to = text.len();
    while at < text.len() {
        let end = text[at..].find('\n').map_or(text.len(), |len| at + len);
        let (line, next) = (&text[at..end], (end + 1).min(text.len()));
        if let Some(open) = fence.as_deref() {
            if fence_close(line, open) {
                fence = None;
            }
        } else if let Some((mark, _)) = fence_open(line) {
            fence = Some(mark);
        } else if let Some(opener) = opener(line) {
            let mut lines = vec![line];
            let mut closed = closes(line, &opener);
            let mut stop = next;
            while !closed && stop < text.len() {
                let end = text[stop..].find('\n').map_or(text.len(), |len| stop + len);
                let more = &text[stop..end];
                closed = closes(more, &opener);
                lines.push(more);
                stop = (end + 1).min(text.len());
            }
            if words_from < at {
                out.push(Part::Words(words_from..at));
            }
            out.push(Part::Call(lines.iter().map(|line| line.trim_end_matches('\r')).collect::<Vec<_>>().join("\n")));
            (words_from, at) = (stop, stop);
            continue;
        } else if end == text.len() {
            // The line has no end yet.
            match begun(line) {
                Begun::Yes => {
                    if words_from < at {
                        out.push(Part::Words(words_from..at));
                    }
                    out.push(Part::Call(line.trim_end_matches('\r').to_string()));
                    words_from = text.len();
                }
                Begun::Maybe if hold => words_to = at,
                _ => {}
            }
        }
        at = next;
    }
    if words_from < words_to {
        out.push(Part::Words(words_from..words_to));
    }
    out
}
