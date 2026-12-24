//! The marks and the lists of the words in the field of a Thread.
//!
//! What the field sends is its text, and the agents read Markdown, so a mark here is the Markdown that writes it (`**bold**`, `*italic*`,
//! `<u>underline</u>`, `~~strike~~`, back ticks for code, `[label](address)` for a link) and a list or a quote is the lead of the line (`- `, `1. `,
//! `> `, a fence of back ticks round a block of code). The words in the field are always this Markdown: what a rich editor does with its marks this file
//! does with their words, it says which marks are on for a selection and, for a command, writes or takes away the marks of exactly those words, so that the
//! same command twice gives the text back. What the field draws of them (`draft_styles`) is read from the same grammar (`found_in`), so a word that the
//! Bold button finds on is a word that is drawn bold.
//!
//! It is pure, text and a selection in and an `Edit` out, and the window applies an edit as one step of undo (`view_format.rs`). Every offset is
//! a byte of the text, on the edge of a character, as the kit counts them.

use std::ops::Range;

/// A mark that goes round some words of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
}

impl Mark {
    /// Every mark, in the order a bar lists them.
    pub(crate) const ALL: [Mark; 5] = [Mark::Bold, Mark::Italic, Mark::Underline, Mark::Strike, Mark::Code];

    /// What is written before the words.
    fn open(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::Underline => "<u>",
            Mark::Strike => "~~",
            Mark::Code => "`",
        }
    }

    /// What is written after them.
    fn close(self) -> &'static str {
        match self {
            Mark::Underline => "</u>",
            other => other.open(),
        }
    }
}

/// What a line, or several lines together, can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Block {
    Bullet,
    Ordered,
    Quote,
    Code,
}

/// A change of the text: the bytes `range` become `insert`, and `select` is what is selected after it, in the new text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    pub(crate) range: Range<usize>,
    pub(crate) insert: String,
    pub(crate) select: Range<usize>,
}

impl Edit {
    /// The text as it is once the change is made.
    #[cfg(test)]
    pub(crate) fn applied(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + self.insert.len());
        out.push_str(&text[..self.range.start]);
        out.push_str(&self.insert);
        out.push_str(&text[self.range.end..]);
        out
    }
}

/// What is on for a selection: a mark is on when every word of the selection is inside it, a block when every line that is not blank is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Active {
    marks: Vec<Mark>,
    blocks: Vec<Block>,
    link: Option<Link>,
}

impl Active {
    pub(crate) fn mark(&self, mark: Mark) -> bool {
        self.marks.contains(&mark)
    }

    pub(crate) fn block(&self, block: Block) -> bool {
        self.blocks.contains(&block)
    }

    /// The link that the whole selection is inside.
    pub(crate) fn link(&self) -> Option<&Link> {
        self.link.as_ref()
    }
}

/// A link `[label](address)`: the bytes of the whole of it, of its label and of its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) whole: Range<usize>,
    pub(crate) label: Range<usize>,
    pub(crate) url: Range<usize>,
}

// ---- lines ----------------------------------------------------------------------------------------------------------------

/// The selection with its ends in order, inside the text and on the edge of a character, and never between the two bytes of a Windows line break (`\r\n`): the kit puts a caret that is
/// asked to stand there before the `\r`, so an edit that began or ended between them would replace one byte less than it says.
pub(super) fn clean(text: &str, sel: &Range<usize>) -> Range<usize> {
    let snap = |at: usize| {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        if text[..at].ends_with('\r') && text[at..].starts_with('\n') {
            at -= 1;
        }
        at
    };
    let (a, b) = (snap(sel.start), snap(sel.end));
    a.min(b)..a.max(b)
}

/// Every line of the text by its bytes, without the break after it: the `\n`, or the `\r\n` that a Windows text has, whose two bytes are no place of a line and no edit may end between them.
/// An empty text is one empty line, and a text that ends in a break ends in an empty line.
pub(super) fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    for (at, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            let end = if at > start && bytes[at - 1] == b'\r' { at - 1 } else { at };
            lines.push(start..end);
            start = at + 1;
        }
    }
    lines.push(start..text.len());
    lines
}

/// Match the line being edited. A final unterminated line follows its previous break.
pub(super) fn break_for(text: &str, line: &Range<usize>) -> &'static str {
    if text[line.end..].starts_with("\r\n") || (line.end == text.len() && text[..line.start].ends_with("\r\n")) {
        "\r\n"
    } else {
        "\n"
    }
}

/// Where the line that byte `from` is in ends: before its break (`\n`, or `\r\n`), or at the end of the text.
pub(super) fn line_end(text: &str, from: usize) -> usize {
    let Some(rel) = text[from..].find('\n') else { return text.len() };
    let end = from + rel;
    if end > from && text.as_bytes()[end - 1] == b'\r' { end - 1 } else { end }
}

/// The line that a byte is in: the break after a line is the last place of that line.
pub(super) fn line_of(lines: &[Range<usize>], at: usize) -> usize {
    lines.iter().position(|line| at <= line.end).unwrap_or(lines.len() - 1)
}

/// The first and the last line that a selection covers. A selection that ends at the very start of a line does not cover that line.
pub(super) fn covered(lines: &[Range<usize>], sel: &Range<usize>) -> (usize, usize) {
    let first = line_of(lines, sel.start);
    let mut last = line_of(lines, sel.end);
    if sel.end > sel.start && last > first && sel.end == lines[last].start {
        last -= 1;
    }
    (first, last)
}

/// The range without the spaces at both of its ends. A range of nothing but spaces is empty, at its start.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let words = &text[range.clone()];
    let head = words.len() - words.trim_start().len();
    if head == words.len() {
        return range.start..range.start;
    }
    let tail = words.len() - words.trim_end().len();
    range.start + head..range.end - tail
}

// ---- fenced blocks of code ----------------------------------------------------------------------------------------------------

/// A block of code between fences: the line of the opening fence and the line of the closing one. A block that is never closed runs to the last line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fence {
    pub(super) open: usize,
    pub(super) close: usize,
    pub(super) closed: bool,
}

/// A Markdown fence starts with at least three identical backticks or tildes after at most three spaces.
fn fence_run(text: &str, line: &Range<usize>) -> Option<(u8, usize)> {
    let words = &text[line.clone()];
    let rest = words.trim_start_matches(' ');
    if words.len() - rest.len() > 3 {
        return None;
    }
    let marker @ (b'`' | b'~') = *rest.as_bytes().first()? else { return None };
    let run = rest.bytes().take_while(|byte| *byte == marker).count();
    (run >= 3).then_some((marker, run))
}

/// Backtick fences cannot have a backtick in the info string. Either fence closes only on its own marker.
pub(super) fn fences_of(text: &str, lines: &[Range<usize>]) -> Vec<Fence> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let opening = fence_run(text, &lines[at]).filter(|(marker, run)| {
            let words = text[lines[at].clone()].trim_start_matches(' ');
            *marker != b'`' || !words[*run..].contains('`')
        });
        let Some((marker, run)) = opening else {
            at += 1;
            continue;
        };
        let close = (at + 1..lines.len()).find(|&line| {
            let words = text[lines[line].clone()].trim_start_matches(' ');
            fence_run(text, &lines[line]).is_some_and(|(other, count)| other == marker && count >= run && words[count..].trim_matches([' ', '\t']).is_empty())
        });
        match close {
            Some(close) => {
                out.push(Fence { open: at, close, closed: true });
                at = close + 1;
            }
            None => {
                out.push(Fence { open: at, close: lines.len() - 1, closed: false });
                at = lines.len();
            }
        }
    }
    out
}

pub(super) fn fence_of(fences: &[Fence], line: usize) -> Option<Fence> {
    fences.iter().copied().find(|fence| fence.open <= line && line <= fence.close)
}

/// A run of back ticks that nothing inside the words closes: one more than the longest run in them, and no fewer than `least` (three for a fence).
fn ticks_for(words: &str, least: usize) -> String {
    let mut longest = 0;
    let mut run = 0;
    for byte in words.bytes() {
        run = if byte == b'`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat((longest + 1).max(least))
}

// ---- the lead of a line ---------------------------------------------------------------------------------------------------

/// What marks a line as an item of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marker {
    Bullet,
    Ordered,
}

/// The lead of a line: its spaces, its quote marks and its list marker, which come before the words.
#[derive(Clone, Debug)]
struct Lead {
    /// Where the spaces that begin the line end.
    indent_end: usize,
    /// How many quote marks the line has, and the bytes of the first one with the space after it.
    quotes: usize,
    first_quote: Option<Range<usize>>,
    /// Where a list marker would begin.
    marker_at: usize,
    /// The list marker and its bytes, not counting the space after it.
    marker: Option<(Marker, Range<usize>)>,
    /// Where the words begin.
    words: usize,
}

fn lead_of(text: &str, line: &Range<usize>) -> Lead {
    let bytes = &text.as_bytes()[line.clone()];
    let base = line.start;
    let mut at = 0;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    let indent_end = at;
    let mut quotes = 0;
    let mut first_quote = None;
    loop {
        let mut mark = at;
        while mark < bytes.len() && bytes[mark] == b' ' {
            mark += 1;
        }
        if mark >= bytes.len() || bytes[mark] != b'>' {
            break;
        }
        let end = mark + 1 + usize::from(bytes.get(mark + 1) == Some(&b' '));
        if first_quote.is_none() {
            first_quote = Some(base + mark..base + end);
        }
        quotes += 1;
        at = end;
    }
    while at < bytes.len() && bytes[at] == b' ' {
        at += 1;
    }
    let marker_at = at;
    let rest = &bytes[at..];
    let spaced = |after: usize| rest.len() == after || rest[after] == b' ' || rest[after] == b'\t';
    let mut marker = None;
    let mut words = at;
    match rest.first() {
        Some(b'-' | b'*' | b'+') if spaced(1) => {
            marker = Some((Marker::Bullet, base + at..base + at + 1));
            words = at + 1 + usize::from(rest.len() > 1);
        }
        Some(digit) if digit.is_ascii_digit() => {
            let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
            if digits <= 9 && matches!(rest.get(digits), Some(b'.' | b')')) && spaced(digits + 1) {
                marker = Some((Marker::Ordered, base + at..base + at + digits + 1));
                words = at + digits + 1 + usize::from(rest.len() > digits + 1);
            }
        }
        _ => {}
    }
    Lead { indent_end: base + indent_end, quotes, first_quote, marker_at: base + marker_at, marker, words: base + words }
}

// ---- marks inside a line ------------------------------------------------------------------------------------------------------

/// A mark found in a line: the bytes of what opens it and of what closes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) mark: Mark,
    pub(super) open: Range<usize>,
    pub(super) close: Range<usize>,
}

impl Span {
    pub(super) fn whole(&self) -> Range<usize> {
        self.open.start..self.close.end
    }

    pub(super) fn inner(&self) -> Range<usize> {
        self.open.end..self.close.start
    }
}

/// The code of a line: runs of back ticks that pair up with a run as long, whose words are read as they are, so no mark is looked for inside them.
fn code_spans(text: &str, range: &Range<usize>) -> Vec<Span> {
    let bytes = &text.as_bytes()[range.clone()];
    let base = range.start;
    let run_at = |at: usize| bytes[at..].iter().take_while(|byte| **byte == b'`').count();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'`' => {
                let ticks = run_at(at);
                let mut next = at + ticks;
                let mut close = None;
                while next < bytes.len() {
                    if bytes[next] == b'`' {
                        let found = run_at(next);
                        if found == ticks {
                            close = Some(next);
                            break;
                        }
                        next += found;
                    } else {
                        next += 1;
                    }
                }
                match close {
                    Some(close) => {
                        out.push(Span { mark: Mark::Code, open: base + at..base + at + ticks, close: base + close..base + close + ticks });
                        at = close + ticks;
                    }
                    None => at += ticks,
                }
            }
            _ => at += 1,
        }
    }
    out
}

/// Whether byte `at` is in one of `code`, the runs of code of a line, which come in the order of the text and never overlap. A line of thousands of them is read at
/// every key, so this is a search and no scan.
fn within(code: &[Span], at: usize) -> bool {
    let next = code.partition_point(|span| span.close.end <= at);
    code.get(next).is_some_and(|span| span.open.start <= at)
}

/// One stroke of a mark that may open it or close it, by what stands round it.
struct Token {
    mark: Mark,
    at: Range<usize>,
    opens: bool,
    closes: bool,
}

/// Whether a run of `stroke` that has `before` on its left and `after` on its right may open a mark and may close one, as the text view of the Thread reads Markdown
/// (the `markdown` crate): it opens before a word and closes after one, and a sign beside it (a bracket, a quote, a full stop) only lets it open when a space or a sign
/// stands on the other side, so the stars of `f(*args, **kwargs)` are stars and those of `**"quoted"**` and of `(**b**)` are marks; stars beside a `~` or an underscore
/// may open and close anyway (`**~~x~~**`). The two ends of the line count as spaces. Only the signs of ASCII are signs here: those of another script read as letters,
/// which can only make more of a mark, as the field has always done.
fn flanks(before: Option<char>, after: Option<char>, stroke: u8) -> (bool, bool) {
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let sign = |c: Option<char>| c.is_some_and(|c| c.is_ascii_punctuation());
    let stroked = |c: Option<char>| stroke == b'*' && matches!(c, Some('*' | '_' | '~'));
    let opens = (!space(after) && (!sign(after) || space(before) || sign(before))) || stroked(after);
    let closes = (!space(before) && (!sign(before) || space(after) || sign(after))) || stroked(before);
    (opens, closes)
}

/// What a stroke does to the marks that are open: it closes the last one of its mark that it may close, and what was opened after that one and never closed is not a mark;
/// where it closes none, and may open one, it is opened.
fn deal(token: Token, open: &mut Vec<Token>, spans: &mut Vec<Span>) {
    if token.closes
        && let Some(found) = open.iter().rposition(|before| before.mark == token.mark)
    {
        let opener = open.remove(found);
        open.truncate(found);
        spans.push(Span { mark: token.mark, open: opener.at, close: token.at });
    } else if token.opens {
        open.push(token);
    }
}

/// The marks of a line that pair up, code included. A mark opens before a word and closes after one, and what opens last closes first.
fn spans_in(text: &str, range: &Range<usize>) -> Vec<Span> {
    let code = code_spans(text, range);
    let words = &text[range.clone()];
    let bytes = words.as_bytes();
    let base = range.start;
    let in_code = |at: usize| within(&code, base + at);
    let mut open: Vec<Token> = Vec::new();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if in_code(at) {
            at += 1;
            continue;
        }
        match bytes[at] {
            b'\\' => at += 2,
            stroke @ (b'*' | b'~') => {
                let run = bytes[at..].iter().take_while(|byte| **byte == stroke).count();
                let (opens, closes) = flanks(words[..at].chars().next_back(), words[at + run..].chars().next(), stroke);
                let here = base + at;
                let token = |mark: Mark, at: Range<usize>| Token { mark, at, opens, closes };
                match (stroke, run) {
                    (b'*', 1) => deal(token(Mark::Italic, here..here + 1), &mut open, &mut spans),
                    (b'*', 2) => deal(token(Mark::Bold, here..here + 2), &mut open, &mut spans),
                    // Three stars are the strokes of both marks, and what was opened last is closed first: where that is the bold the run is the bold and then the italic
                    // (`***a***`), and where it is the italic or none is open it is the italic and then the bold, which closes both of `**a *b***` and opens both of `***a***`.
                    (b'*', 3) => {
                        let bold_last = open.iter().rev().find(|before| matches!(before.mark, Mark::Bold | Mark::Italic)).is_some_and(|before| before.mark == Mark::Bold);
                        let (first, second) = if closes && bold_last {
                            (token(Mark::Bold, here..here + 2), token(Mark::Italic, here + 2..here + 3))
                        } else {
                            (token(Mark::Italic, here..here + 1), token(Mark::Bold, here + 1..here + 3))
                        };
                        deal(first, &mut open, &mut spans);
                        deal(second, &mut open, &mut spans);
                    }
                    (b'~', 2) => deal(token(Mark::Strike, here..here + 2), &mut open, &mut spans),
                    _ => {}
                }
                at += run;
            }
            b'<' if words[at..].starts_with("<u>") => {
                deal(Token { mark: Mark::Underline, at: base + at..base + at + 3, opens: true, closes: false }, &mut open, &mut spans);
                at += 3;
            }
            b'<' if words[at..].starts_with("</u>") => {
                deal(Token { mark: Mark::Underline, at: base + at..base + at + 4, opens: false, closes: true }, &mut open, &mut spans);
                at += 4;
            }
            _ => at += 1,
        }
    }
    spans.extend(code);
    spans.sort_by_key(|span| span.open.start);
    spans
}

/// The links of a line: `[label](address)`, not an image and not inside code.
fn links_in(text: &str, range: &Range<usize>) -> Vec<Link> {
    let code = code_spans(text, range);
    let bytes = text.as_bytes();
    let in_code = |at: usize| within(&code, at);
    let mut out = Vec::new();
    let mut at = range.start;
    while at < range.end {
        match bytes[at] {
            b'\\' => at += 2,
            b'[' if !in_code(at) && !(at > range.start && bytes[at - 1] == b'!') => match link_from(text, at, range.end) {
                Some(link) => {
                    at = link.whole.end;
                    out.push(link);
                }
                None => at += 1,
            },
            _ => at += 1,
        }
    }
    out
}

/// The link that begins at the bracket `open`, if the label closes and an address in parentheses follows it before `end`.
fn link_from(text: &str, open: usize, end: usize) -> Option<Link> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut at = open;
    let close = loop {
        if at >= end {
            return None;
        }
        match bytes[at] {
            b'\\' => at += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    break at;
                }
            }
            _ => {}
        }
        at += 1;
    };
    if close + 1 >= end || bytes[close + 1] != b'(' {
        return None;
    }
    let url = close + 2;
    let mut depth = 1usize;
    let mut at = url;
    let url_end = loop {
        if at >= end {
            return None;
        }
        match bytes[at] {
            b'\\' => at += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    break at;
                }
            }
            _ => {}
        }
        at += 1;
    };
    Some(Link { whole: open..url_end + 1, label: open + 1..close, url: url..url_end })
}

// ---- what the field draws -----------------------------------------------------------------------------------------------------

/// A fenced block of code by its bytes: the line of the opening fence (with what is written after the ticks), the lines of code between the fences (empty where there is
/// none), and the line of the closing fence, which a block that is never closed does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Fenced {
    pub(super) open: Range<usize>,
    pub(super) code: Range<usize>,
    pub(super) close: Option<Range<usize>>,
}

/// What the grammar finds in a text, for the field to draw: the marks that pair up, the links, the leads of the quoted lines and the list markers, and the fenced blocks.
/// Nothing is looked for inside a fenced block, and what does not pair up (`**bold` with no end) is not found, so it is drawn as the words it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// The marks, code included, in the order of where they begin.
    pub(super) spans: Vec<Span>,
    pub(super) links: Vec<Link>,
    /// The quote marks that begin a line, with the spaces round them.
    pub(super) quotes: Vec<Range<usize>>,
    /// The markers of the items of a list: `-`, `*`, `+`, `1.`.
    pub(super) items: Vec<Range<usize>>,
    pub(super) fenced: Vec<Fenced>,
}

/// What the grammar finds in `text`.
pub(super) fn found_in(text: &str) -> Found {
    let lines = line_ranges(text);
    let fences = fences_of(text, &lines);
    let mut found = Found::default();
    for fence in &fences {
        let open = lines[fence.open].clone();
        let last = if fence.closed { fence.close.saturating_sub(1) } else { fence.close };
        let code = if fence.open < last { lines[fence.open + 1].start..lines[last].end } else { open.end..open.end };
        found.fenced.push(Fenced { open, code, close: fence.closed.then(|| lines[fence.close].clone()) });
    }
    for (row, line) in lines.iter().enumerate() {
        if fence_of(&fences, row).is_some() {
            continue;
        }
        let lead = lead_of(text, line);
        if let Some(quote) = &lead.first_quote {
            found.quotes.push(quote.start..lead.marker_at.max(quote.end));
        }
        if let Some((_, marker)) = &lead.marker {
            found.items.push(marker.clone());
        }
        let words = lead.words.min(line.end)..line.end;
        found.spans.extend(spans_in(text, &words));
        found.links.extend(links_in(text, &words));
    }
    found.spans.sort_by_key(|span| span.open.start);
    found
}

// ---- the words of a selection -------------------------------------------------------------------------------------------------

/// The words of one line that a selection covers, without the spaces at their ends, and the words of the line they are among.
struct Segment {
    words: Range<usize>,
    line_words: Range<usize>,
}

fn segments(text: &str, lines: &[Range<usize>], first: usize, last: usize, sel: &Range<usize>) -> Vec<Segment> {
    (first..=last)
        .filter_map(|at| {
            let line = &lines[at];
            let line_words = lead_of(text, line).words..line.end;
            let (from, to) = (sel.start.max(line_words.start), sel.end.min(line_words.end));
            if from >= to {
                return None;
            }
            let words = trimmed(text, from..to);
            (!words.is_empty()).then_some(Segment { words, line_words })
        })
        .collect()
}

/// The innermost mark of its kind that holds all of `words`.
fn covering(spans: &[Span], mark: Mark, words: &Range<usize>) -> Option<Span> {
    spans.iter().filter(|span| span.mark == mark && span.open.start <= words.start && words.end <= span.close.end).min_by_key(|span| span.whole().len()).cloned()
}

fn mark_is_on(text: &str, lines: &[Range<usize>], (first, last): (usize, usize), sel: &Range<usize>, mark: Mark) -> bool {
    if sel.is_empty() {
        let line = &lines[first];
        let start = lead_of(text, line).words;
        let caret = sel.start.max(start);
        return spans_in(text, &(start..line.end)).iter().any(|span| span.mark == mark && span.open.end <= caret && caret <= span.close.start);
    }
    let segments = segments(text, lines, first, last, sel);
    !segments.is_empty() && segments.iter().all(|segment| covering(&spans_in(text, &segment.line_words), mark, &segment.words).is_some())
}

/// The lines that a block command is about: the ones that are not blank, or the one line there is.
fn counted(text: &str, lines: &[Range<usize>], first: usize, last: usize) -> Vec<usize> {
    let some: Vec<usize> = (first..=last).filter(|at| !text[lines[*at].clone()].trim().is_empty()).collect();
    if some.is_empty() && first == last { vec![first] } else { some }
}

fn block_is_on(text: &str, lines: &[Range<usize>], (first, last): (usize, usize), block: Block) -> bool {
    let counted = counted(text, lines, first, last);
    !counted.is_empty()
        && counted.iter().all(|at| {
            let lead = lead_of(text, &lines[*at]);
            match block {
                Block::Bullet => matches!(lead.marker, Some((Marker::Bullet, _))),
                Block::Ordered => matches!(lead.marker, Some((Marker::Ordered, _))),
                Block::Quote => lead.quotes > 0,
                Block::Code => false,
            }
        })
}

/// Whether the selection is inside a fenced block of code, where nothing is a mark.
fn in_code_block(text: &str, sel: &Range<usize>) -> bool {
    let lines = line_ranges(text);
    let (first, last) = covered(&lines, sel);
    let fences = fences_of(text, &lines);
    (first..=last).any(|at| fence_of(&fences, at).is_some())
}

// ---- what the bar asks ------------------------------------------------------------------------------------------------------

/// What is on for the selection `sel` of `text`: the marks, the blocks and the link that all of it is inside.
pub(crate) fn active(text: &str, sel: Range<usize>) -> Active {
    let sel = clean(text, &sel);
    let lines = line_ranges(text);
    let rows = covered(&lines, &sel);
    let fences = fences_of(text, &lines);
    let mut now = Active::default();
    if (rows.0..=rows.1).any(|at| fence_of(&fences, at).is_some()) {
        // Code is on for words that are in one block, and for no others: the command would put a fence round all of them.
        if fence_around(&fences, rows).is_some() {
            now.blocks.push(Block::Code);
        }
        return now;
    }
    for mark in Mark::ALL {
        if mark_is_on(text, &lines, rows, &sel, mark) {
            now.marks.push(mark);
        }
    }
    for block in [Block::Bullet, Block::Ordered, Block::Quote] {
        if block_is_on(text, &lines, rows, block) {
            now.blocks.push(block);
        }
    }
    now.link = link_at(text, &sel);
    now
}

/// Whether there is something to format: words are selected, and they are not inside a block of code.
pub(crate) fn allows(text: &str, sel: Range<usize>) -> bool {
    let sel = clean(text, &sel);
    !sel.is_empty() && text[sel.clone()].chars().any(|c| !c.is_whitespace()) && !in_code_block(text, &sel)
}

// ---- commands -------------------------------------------------------------------------------------------------------------------

/// A change of some bytes that a command makes, with the part of the new words that stays selected, counted from their start.
struct Piece {
    old: Range<usize>,
    new: String,
    select: Range<usize>,
}

/// The pieces, from the first to the last and apart from one another, as one edit: what lies between them stays.
fn splice(text: &str, pieces: Vec<Piece>) -> Option<Edit> {
    let start = pieces.first()?.old.start;
    let end = pieces.last()?.old.end;
    let mut insert = String::new();
    let mut at = start;
    let mut select = 0..0;
    for (number, piece) in pieces.iter().enumerate() {
        insert.push_str(&text[at..piece.old.start]);
        if number == 0 {
            select.start = insert.len() + piece.select.start;
        }
        let from = insert.len();
        insert.push_str(&piece.new);
        if number + 1 == pieces.len() {
            select.end = from + piece.select.end;
        }
        at = piece.old.end;
    }
    Some(Edit { range: start..end, insert, select: start + select.start..start + select.end })
}

/// `words` with `mark` round what is not blank in it, the spaces at its ends staying outside.
fn wrapped(words: &str, open: &str, close: &str) -> String {
    let inner = words.trim();
    if inner.is_empty() {
        return words.to_string();
    }
    let head = words.len() - words.trim_start().len();
    let tail = words.len() - words.trim_end().len();
    format!("{}{open}{inner}{close}{}", &words[..head], &words[words.len() - tail..])
}

/// Turns `mark` on for the selection, or off when it is on for all of it. A selection with no words is the place to write the pair of a mark, with
/// the caret between, or the mark that the caret is inside is taken away. Nothing for words inside a block of code.
pub(crate) fn toggle_mark(text: &str, sel: Range<usize>, mark: Mark) -> Option<Edit> {
    let sel = clean(text, &sel);
    let lines = line_ranges(text);
    let rows = covered(&lines, &sel);
    let fences = fences_of(text, &lines);
    if (rows.0..=rows.1).any(|at| fence_of(&fences, at).is_some()) {
        return None;
    }
    if sel.is_empty() {
        return toggle_at_caret(text, &lines[rows.0], sel.start, mark);
    }
    // At the start of a line the empty strike pair has a selected space between the strokes (see toggle_at_caret).
    if mark == Mark::Strike && &text[sel.clone()] == " "
        && let Some(prefix) = text[lines[rows.0].start..sel.start].strip_suffix("~~")
        && starts_fence(prefix) && text[sel.end..].starts_with("~~") && !text[sel.end..].starts_with("~~~")
    {
        let start = sel.start - 2;
        return Some(Edit { range: start..sel.end + 2, insert: String::new(), select: start..start });
    }
    let segments = segments(text, &lines, rows.0, rows.1, &sel);
    if segments.is_empty() {
        return None;
    }
    let on = mark_is_on(text, &lines, rows, &sel, mark);
    let pieces = segments
        .iter()
        .filter_map(|segment| {
            let spans = spans_in(text, &segment.line_words);
            if on { unmarked(text, &spans, mark, &segment.words) } else { marked(text, &spans, mark, &segment.words) }
        })
        .collect();
    let edit = splice(text, pieces)?;
    reads_back(text, &edit, mark, !on).then_some(edit)
}

/// The text as it is once `edit` is made.
fn after(text: &str, edit: &Edit) -> String {
    let mut out = String::with_capacity(text.len() + edit.insert.len());
    out.push_str(&text[..edit.range.start]);
    out.push_str(&edit.insert);
    out.push_str(&text[edit.range.end..]);
    out
}

/// Whether the words that stay selected are read as what the command was for once `edit` is made: each line of them is exactly the inside of a mark (`on`), or `mark` is not on for them.
/// A stroke that has joined a run of the same stroke that stands beside it (`2*3*4` with a mark at its edge), or one that crosses a mark that was there, is not read as it was written, and
/// a command that would leave words so does nothing: the words are never rewritten into a reading that the person did not ask for, and the same command twice gives them back.
fn reads_back(text: &str, edit: &Edit, mark: Mark, on: bool) -> bool {
    let now = after(text, edit);
    let sel = clean(&now, &edit.select);
    let lines = line_ranges(&now);
    let rows = covered(&lines, &sel);
    if !on {
        return !mark_is_on(&now, &lines, rows, &sel, mark);
    }
    // The words of a line that is not the last of the selection run to its end, so they may take in the stroke that closes the mark; what the mark holds may not be more than the words.
    let segments = segments(&now, &lines, rows.0, rows.1, &sel);
    !segments.is_empty()
        && segments.iter().all(|segment| {
            spans_in(&now, &segment.line_words).iter().any(|span| {
                let inner = trimmed(&now, span.inner());
                span.mark == mark && span.open.start <= segment.words.start && segment.words.end <= span.close.end && segment.words.start <= inner.start && inner.end <= segment.words.end
            })
        })
}

/// The words taken out of the mark that holds them: the mark closes before them and opens again after them, when there is more of it on either side.
fn unmarked(text: &str, spans: &[Span], mark: Mark, words: &Range<usize>) -> Option<Piece> {
    let span = covering(spans, mark, words)?;
    let mut inner = span.inner();
    // Code that has a space at each end because it holds a back tick there (`` ` a ` ``) gives those two spaces back.
    let held = &text[inner.clone()];
    if mark == Mark::Code && held.starts_with(' ') && held.ends_with(' ') && !held.trim().is_empty() {
        inner = inner.start + 1..inner.end - 1;
    }
    let part = words.start.max(inner.start)..words.end.min(inner.end);
    if part.start >= part.end {
        return None;
    }
    let (open, close) = (&text[span.open.clone()], &text[span.close.clone()]);
    let before = wrapped(&text[inner.start..part.start], open, close);
    let after = wrapped(&text[part.end..inner.end], open, close);
    let select = before.len()..before.len() + part.len();
    Some(Piece { old: span.whole(), new: format!("{before}{}{after}", &text[part]), select })
}

/// The words in the mark: every mark of the same kind that they touch is joined into the one, and the marks that only part of the words are inside are taken in whole,
/// so that no two marks cross.
fn marked(text: &str, spans: &[Span], mark: Mark, words: &Range<usize>) -> Option<Piece> {
    let mut whole = words.clone();
    loop {
        let mut grown = false;
        for span in spans {
            let touches = span.open.start < whole.end && whole.start < span.close.end;
            let inside = whole.start <= span.open.start && span.close.end <= whole.end;
            let around = span.open.start <= whole.start && whole.end <= span.close.end;
            // The code that holds the words is taken in whole too: no mark is written inside a run of code.
            if touches && !inside && (!around || (span.mark == Mark::Code && mark != Mark::Code)) {
                whole = whole.start.min(span.open.start)..whole.end.max(span.close.end);
                grown = true;
            }
        }
        if !grown {
            break;
        }
    }
    // What is dropped from the words: the strokes of the marks of the same kind, and for code the strokes of all the others, which code does not read.
    let mut dropped: Vec<Range<usize>> = spans
        .iter()
        .filter(|span| span.mark == mark || (mark == Mark::Code && span.mark != Mark::Code))
        .filter(|span| whole.start <= span.open.start && span.close.end <= whole.end)
        .flat_map(|span| [span.open.clone(), span.close.clone()])
        .collect();
    dropped.sort_by_key(|range| range.start);
    let mut inner = String::new();
    let mut at = whole.start;
    for range in &dropped {
        inner.push_str(&text[at..range.start]);
        at = range.end;
    }
    inner.push_str(&text[at..whole.end]);
    let (open, close) = if mark == Mark::Code {
        let fence = ticks_for(&inner, 1);
        let pad = inner.starts_with('`') || inner.ends_with('`');
        if pad { (format!("{fence} "), format!(" {fence}")) } else { (fence.clone(), fence) }
    } else {
        (mark.open().to_string(), mark.close().to_string())
    };
    let select = open.len()..open.len() + inner.len();
    Some(Piece { old: whole, new: format!("{open}{inner}{close}"), select })
}

fn starts_fence(prefix: &str) -> bool {
    prefix.len() <= 3 && prefix.bytes().all(|b| b == b' ')
}

/// A mark with no words selected: its pair with the caret between, or the pair that holds the caret taken away.
fn toggle_at_caret(text: &str, line: &Range<usize>, caret: usize, mark: Mark) -> Option<Edit> {
    let start = lead_of(text, line).words;
    let caret = caret.max(start);
    if let Some(pair) = empty_pair(text, caret, mark) {
        return Some(Edit { select: pair.start..pair.start, range: pair, insert: String::new() });
    }
    let spans = spans_in(text, &(start..line.end));
    let holding = spans.iter().filter(|span| span.mark == mark && span.open.end <= caret && caret <= span.close.start).min_by_key(|span| span.whole().len());
    if let Some(span) = holding {
        let at = span.whole().start + (caret - span.open.end);
        return Some(Edit { range: span.whole(), insert: text[span.inner()].to_string(), select: at..at });
    }
    let at = caret + mark.open().len();
    // Four tildes here would start a code block. Typing replaces the space, and the same command takes the pair away.
    if mark == Mark::Strike && starts_fence(&text[line.start..caret]) && !text[caret..].starts_with('~') {
        return Some(Edit { range: caret..caret, insert: "~~ ~~".into(), select: at..at + 1 });
    }
    let edit = Edit { range: caret..caret, insert: format!("{}{}", mark.open(), mark.close()), select: at..at };
    // A pair that stands in a run of the same stroke is not read as a pair, and the same command could not take it away again; it stands in the empty pair of a mark of a longer stroke, the one
    // place where a run of its stroke is its own (`a**«»**b` with italic).
    let nested = Mark::ALL.into_iter().any(|other| other.open().len() > mark.open().len() && empty_pair(text, caret, other).is_some());
    (nested || empty_pair(&after(text, &edit), at, mark).is_some()).then_some(edit)
}

/// The pair of `mark` with nothing between it, that the caret stands in. It holds no words, so no span finds it, and a run of the same stroke that is longer than
/// the pair is another mark's (the caret inside `****` is bold's, and italic goes in beside it).
fn empty_pair(text: &str, caret: usize, mark: Mark) -> Option<Range<usize>> {
    let (open, close) = (mark.open(), mark.close());
    let before = text[..caret].strip_suffix(open)?;
    let after = text[caret..].strip_prefix(close)?;
    if mark != Mark::Underline {
        let stroke = open.chars().next()?;
        if before.ends_with(stroke) || after.starts_with(stroke) {
            return None;
        }
    }
    Some(caret - open.len()..caret + close.len())
}

/// Turns `block` on for the lines of the selection, or off when it is on for all of them. A list or a quote is the lead of each line that is not blank; code
/// is a fence round the lines, and a selection inside a fenced block takes the fences away.
pub(crate) fn toggle_block(text: &str, sel: Range<usize>, block: Block) -> Option<Edit> {
    let sel = clean(text, &sel);
    let lines = line_ranges(text);
    let rows = covered(&lines, &sel);
    let fences = fences_of(text, &lines);
    if block == Block::Code {
        return toggle_code_block(text, &lines, &fences, rows);
    }
    if (rows.0..=rows.1).any(|at| fence_of(&fences, at).is_some()) {
        return None;
    }
    let counted = counted(text, &lines, rows.0, rows.1);
    if counted.is_empty() {
        return None;
    }
    let on = block_is_on(text, &lines, rows, block);
    let region = lines[rows.0].start..lines[rows.1].end;
    let mut new_text = String::new();
    // For each line: where its words began and where they begin now.
    let mut moved = Vec::new();
    let mut number = 1;
    for (at, line) in lines.iter().enumerate().take(rows.1 + 1).skip(rows.0) {
        if at > rows.0 {
            // The break that stood between the two lines stays what it was: `\n`, or the `\r\n` of a Windows text.
            new_text.push_str(&text[lines[at - 1].end..line.start]);
        }
        let new_start = region.start + new_text.len();
        if !counted.contains(&at) {
            number = 1;
            new_text.push_str(&text[line.clone()]);
            moved.push((line.start, new_start));
            continue;
        }
        let lead = lead_of(text, line);
        let new = rewritten(text, line, &lead, block, on, number);
        number += 1;
        let words = (lead.words - line.start) as isize + new.len() as isize - line.len() as isize;
        moved.push((lead.words, new_start + words as usize));
        new_text.push_str(&new);
    }
    let map = |at: usize| {
        let row = line_of(&lines, at).clamp(rows.0, rows.1) - rows.0;
        let (old_words, new_words) = moved[row];
        if at >= old_words { new_words + (at - old_words) } else { new_words }
    };
    Some(Edit { select: map(sel.start)..map(sel.end), range: region, insert: new_text })
}

/// The line with `block` put on, or taken off when `on`; `number` is the place of the line in a numbered list.
fn rewritten(text: &str, line: &Range<usize>, lead: &Lead, block: Block, on: bool, number: u32) -> String {
    let head = |end: usize| &text[line.start..end];
    let tail = |from: usize| &text[from..line.end];
    match (block, on) {
        (Block::Bullet | Block::Ordered, true) => {
            let at = lead.marker.as_ref().map_or(lead.marker_at, |(_, marker)| marker.start);
            format!("{}{}", head(at), tail(lead.words))
        }
        (Block::Bullet | Block::Ordered, false) => {
            let marker = if block == Block::Bullet { "- ".to_string() } else { format!("{number}. ") };
            match &lead.marker {
                Some((_, old)) => format!("{}{marker}{}", head(old.start), tail(lead.words)),
                None => format!("{}{marker}{}", head(lead.marker_at), tail(lead.marker_at)),
            }
        }
        (Block::Quote, true) => {
            let quote = lead.first_quote.clone().unwrap_or(lead.marker_at..lead.marker_at);
            format!("{}{}", head(quote.start), tail(quote.end))
        }
        (Block::Quote, false) if lead.quotes > 0 => line_words(text, line),
        (Block::Quote, false) => format!("{}> {}", head(lead.indent_end), tail(lead.indent_end)),
        (Block::Code, _) => line_words(text, line),
    }
}

fn line_words(text: &str, line: &Range<usize>) -> String {
    text[line.clone()].to_string()
}

/// The fenced block that holds every line of the rows: the one that the first row is in, when the last row is in it too.
fn fence_around(fences: &[Fence], rows: (usize, usize)) -> Option<Fence> {
    fence_of(fences, rows.0).filter(|fence| rows.1 <= fence.close)
}

/// Code as a block: a fence line before the lines and after them, or the two taken away when the selection is in one fenced block. Words that hold whole blocks are all put in a fence
/// of their own, longer than any run of back ticks that they hold, so that the fences they have are words of the new block and none of them ends it. Words that cut a block in two
/// (one end of the selection is in it and the other is not) get nothing: a fence round them would break the block's own.
fn toggle_code_block(text: &str, lines: &[Range<usize>], fences: &[Fence], rows: (usize, usize)) -> Option<Edit> {
    let held = fence_around(fences, rows);
    if held.is_none() && (rows.0..=rows.1).filter_map(|at| fence_of(fences, at)).any(|fence| fence.open < rows.0 || rows.1 < fence.close) {
        return None;
    }
    if let Some(fence) = held {
        let body = fence.open + 1..if fence.closed { fence.close } else { fence.close + 1 };
        let range = lines[fence.open].start..lines[fence.close].end;
        let insert = if body.is_empty() { String::new() } else { text[lines[body.start].start..lines[body.end - 1].end].to_string() };
        let select = range.start..range.start + insert.len();
        return Some(Edit { range, insert, select });
    }
    let range = lines[rows.0].start..lines[rows.1].end;
    let words = &text[range.clone()];
    let fence = ticks_for(words, 3);
    let newline = break_for(text, &lines[rows.0]);
    let from = range.start + fence.len() + newline.len();
    Some(Edit { insert: format!("{fence}{newline}{words}{newline}{fence}"), select: from..from + words.len(), range })
}

// ---- links ----------------------------------------------------------------------------------------------------------------------

/// The link that all of the selection is inside, when the selection is in one line.
pub(crate) fn link_at(text: &str, sel: &Range<usize>) -> Option<Link> {
    let sel = clean(text, sel);
    let lines = line_ranges(text);
    let line = &lines[line_of(&lines, sel.start)];
    if sel.end > line.end {
        return None;
    }
    links_in(text, line).into_iter().find(|link| link.whole.start <= sel.start && sel.end <= link.whole.end)
}

/// Puts `url` behind the words that are selected, as a link; a link that holds the selection gets the address instead, or is taken away for an address
/// that is empty. A selection that is not words of one line, or that is inside a block of code, gets nothing. With no address the caret stands between
/// the parentheses, ready for one.
pub(crate) fn set_link(text: &str, sel: Range<usize>, url: &str) -> Option<Edit> {
    let sel = clean(text, &sel);
    let url = address(url);
    if let Some(link) = link_at(text, &sel) {
        if url.is_empty() {
            return unlink(text, sel);
        }
        let label = link.label.clone();
        return Some(Edit { range: link.url, insert: url, select: label });
    }
    if !allows(text, sel.clone()) || text[sel.clone()].contains('\n') || cuts_code_or_link(text, &sel) {
        return None;
    }
    let label = &text[sel.clone()];
    let select = if url.is_empty() {
        let at = sel.start + 1 + label.len() + 2;
        at..at
    } else {
        sel.start + 1..sel.start + 1 + label.len()
    };
    Some(Edit { insert: format!("[{label}]({url})"), select, range: sel })
}

/// Whether the words of the selection are in part of a run of code, or touch a link that does not hold them: a link made of them would be written inside code, where it is no link, or
/// cut a link in two or have one in its label. Code that they hold whole is no trouble: the link goes round it.
fn cuts_code_or_link(text: &str, sel: &Range<usize>) -> bool {
    let lines = line_ranges(text);
    let line = &lines[line_of(&lines, sel.start)];
    let touches = |whole: &Range<usize>| whole.start < sel.end.max(sel.start + 1) && sel.start < whole.end;
    let cut = code_spans(text, line).iter().map(Span::whole).any(|whole| touches(&whole) && !(sel.start <= whole.start && whole.end <= sel.end));
    cut || links_in(text, line).iter().any(|link| touches(&link.whole))
}

/// The link that holds the selection taken away, its label staying as plain words and selected.
pub(crate) fn unlink(text: &str, sel: Range<usize>) -> Option<Edit> {
    let link = link_at(text, &sel)?;
    let label = text[link.label].to_string();
    let select = link.whole.start..link.whole.start + label.len();
    Some(Edit { range: link.whole, insert: label, select })
}

/// An address as it is written in a link: no spaces round it and none inside it.
fn address(url: &str) -> String {
    url.split_whitespace().collect::<Vec<_>>().join("%20")
}

/// The address that a copied text is, if it is only one: a web address or a mail address, ready to go behind some words.
pub(crate) fn url_of(copied: &str) -> Option<String> {
    let copied = copied.trim();
    let known = ["http://", "https://", "mailto:"].iter().any(|scheme| copied.len() > scheme.len() && copied.to_ascii_lowercase().starts_with(scheme));
    (known && !copied.contains(char::is_whitespace)).then(|| copied.to_string())
}

// ---- the address typed for a link ----------------------------------------------------------------------------------------------

/// The endings of a name that is a file and not a country's: `readme.md` typed in the box of a link is a path, and `example.com` is a web address.
const FILE_ENDINGS: [&str; 24] =
    ["md", "txt", "rs", "toml", "json", "yaml", "yml", "js", "ts", "tsx", "jsx", "py", "go", "sh", "html", "css", "csv", "pdf", "png", "jpg", "jpeg", "gif", "svg", "lock"];

/// The address that what is typed in the box of a link is, ready to go behind some words: what was typed with the spaces at its ends taken off. A name of a site with no scheme
/// before it (`example.com/docs`) is given `https://`, and anything else (a scheme that is there already, a mail address, a path, an anchor) goes as it was typed. Nothing for
/// words that are blank.
pub(crate) fn typed_address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let host = typed.split(['/', '?', '#']).next().unwrap_or(typed);
    let labels: Vec<&str> = host.split('.').collect();
    let ending = labels.last().copied().unwrap_or("");
    let site = labels.len() > 1
        && labels.iter().all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && ending.len() >= 2
        && ending.chars().all(|c| c.is_ascii_alphabetic())
        && !FILE_ENDINGS.contains(&ending.to_ascii_lowercase().as_str());
    let bare = site && !typed.contains(char::is_whitespace) && !typed.contains("://");
    Some(if bare { format!("https://{typed}") } else { typed.to_string() })
}

// ---- a list that goes on -------------------------------------------------------------------------------------------------------

/// What the key that begins another line does at the end of an item of a list: the next item begins, with the lead of this one (its spaces and quote marks) and the next number
/// of an ordered list; an item with no words in it ends the list instead, and its marker is taken away. The words that stand after the caret go with the new item, as they do where
/// the key splits a line in the middle. Nothing for a selection, for a caret that is on the marker itself, for a line that is no item (a dash with no space after it is none), and
/// for a line of a block of code: the key is a plain line break there. The numbers that follow are not counted again: a list in Markdown is read from its first number.
pub(crate) fn continue_list(text: &str, sel: Range<usize>) -> Option<Edit> {
    let sel = clean(text, &sel);
    if !sel.is_empty() {
        return None;
    }
    let caret = sel.start;
    let lines = line_ranges(text);
    let row = line_of(&lines, caret);
    if fence_of(&fences_of(text, &lines), row).is_some() {
        return None;
    }
    let line = &lines[row];
    let lead = lead_of(text, line);
    let (kind, marker) = lead.marker.clone()?;
    if !text[marker.end..line.end].starts_with([' ', '\t']) || caret < lead.words {
        return None;
    }
    if text[lead.words..line.end].trim().is_empty() {
        // The quote marks that stand before the marker stay: the quote goes on after the list.
        let from = if lead.quotes == 0 { line.start } else { lead.marker_at };
        return Some(Edit { range: from..line.end, insert: String::new(), select: from..from });
    }
    let next = match kind {
        Marker::Bullet => text[marker].to_string(),
        Marker::Ordered => {
            let number = text[marker.start..marker.end - 1].parse::<u64>().ok()?;
            format!("{}{}", number + 1, &text[marker.end - 1..marker.end])
        }
    };
    let after = &text[caret..line.end];
    let spaces = after.len() - after.trim_start_matches(' ').len();
    let insert = format!("{}{}{next} ", break_for(text, line), &text[line.start..lead.marker_at]);
    let at = caret + insert.len();
    Some(Edit { range: caret..caret + spaces, insert, select: at..at })
}

// ---- a quote that is put in ------------------------------------------------------------------------------------------------------

/// The change that puts `words` into the draft as a quote: the way in for a feature that quotes what a person is looking at (a line of the Thread or of a diff) into their reply.
/// Every line of the words stands behind `> ` (an empty one behind `>` alone), with a blank line between the quote and what stands before it, and the caret goes to the line after
/// one more blank line, where the comment is written: that blank line keeps the comment from being read as one more line of the quote. What stood after the caret on its line goes
/// on a line of its own below the comment's. No byte of the words is changed, so a fenced block in them is still one, every line of it quoted. Nothing for words that are only blanks.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn quote_in(text: &str, at: usize, words: &str) -> Option<Edit> {
    let words = words.trim_end_matches('\n');
    if words.trim().is_empty() {
        return None;
    }
    let at = clean(text, &(at..at)).start;
    let (before, after) = text.split_at(at);
    let lead = if before.is_empty() || before.ends_with("\n\n") {
        ""
    } else if before.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let quoted: Vec<String> = words.split('\n').map(|line| if line.is_empty() { ">".to_string() } else { format!("> {line}") }).collect();
    let mut insert = format!("{lead}{}\n\n", quoted.join("\n"));
    let caret = at + insert.len();
    if !after.is_empty() && !after.starts_with('\n') {
        insert.push('\n');
    }
    Some(Edit { range: at..at, insert, select: caret..caret })
}
