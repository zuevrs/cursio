//! The words of a draft drawn as what they say, from the one text that the field holds.
//!
//! The field's text is the Markdown that is sent (`prompt_marks.rs` writes the marks and says where they are), and nothing here changes it. What the field draws is a reading of that
//! text: the words between `**` and `**` in bold with the stars not drawn, the words of a link in the colour of a link with the brackets and the address not drawn, a block of code
//! on a ground of its own with its paired fences hidden. A mark that does not pair up (`**bold` with no end) is not a mark, so it is drawn as the characters it is, and nothing is looked for
//! inside a block of code. What is drawn as a mark, a quote, a bullet or a fence is what the Thread draws as one when the draft is sent (`Confirmed`): where the two read a line
//! differently, the characters are left as they were typed. The other look, `Look::Markdown`, draws the text as it is, in the same field.
//!
//! A character that is not drawn has no width, so two offsets of the text can stand at the same place of the screen: the one before the stars that close a word and the one after them.
//! Everything that a person does with the caret goes by what is seen: `Styled::class` says which offsets are one place, `inside` finds a caret that stands in a character that is not
//! drawn (which no click can put it in), `settled` makes a selection of the words that are seen, with the stars of every mark that it takes whole (so that a copy is `**bold**` and
//! a cut is the whole of it), and `cut` is what Backspace and Delete take: one letter that is seen, and the stars with it where it was the last letter of its mark, so that no `****`
//! is left to show. Every offset is a byte of the text on the edge of a character, as the kit counts them; none of this is ever stored: it is read from the text again where the text changes.

use super::prompt_marks::{self, Mark};
use crate::whole_letters::{edge_after, edge_before};
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use std::collections::HashSet;
use std::ops::Range;
use std::panic::AssertUnwindSafe;

/// How the field draws its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Look {
    /// The marks are drawn as what they say and the characters that write them are not drawn.
    #[default]
    Formatted,
    /// The words are drawn as they are written.
    Markdown,
}

/// The most bytes of a draft that is drawn in place: a longer one is drawn as the Markdown it is, because every key would read all of it again. The library that reads Markdown for the
/// Thread takes a few thousandths of a second for sixteen kilobytes of words and marks, and up to a fifth of a second for the same of stars that nothing closes.
pub(super) const MOST: usize = 16 * 1024;

/// The most blocks that may nest at the start of a line (`> - > x`) for the library to be let at a draft: it takes the square of the depth of them, so a line of twenty thousand
/// bullets holds the window for most of a minute, and no person writes more than a few.
const DEEPEST: usize = 8;

/// What the reader of the Thread (`markdown`, set as the text view and `library_safe` set it) finds in a draft: where its marks, links, quotes, items and code are. A character is left out
/// of the drawing only where that reader leaves it out too, so the draft shows what the Thread shows once it is sent, and a quote, a bullet or a fence is drawn only where it has one.
/// The grammar of `prompt_marks.rs` reads a line at a time and knows neither a block of indented code, nor a formula, nor a mark that runs over a line break, so it can find a mark where
/// the Thread finds none: such a mark is drawn as written. The other way is left alone, a mark that only the reader finds is not drawn as one. A draft is drawn with less than the Thread
/// shows, never with more.
#[derive(Default)]
struct Confirmed {
    marks: HashSet<(Mark, usize, usize)>,
    links: HashSet<(usize, usize)>,
    /// The places of blocks and runs of code and of formulas, where the words of a mark are not read as a mark.
    code: Vec<Range<usize>>,
    /// The places of the quotes and of the items of lists, and the bounds of every block of code.
    quotes: Vec<Range<usize>>,
    items: Vec<Range<usize>>,
    blocks: Vec<Range<usize>>,
}

impl Confirmed {
    /// The reading of `text`, or none where the library panics on it (the Thread sets such words as plain lines, `library_safe`) or where a line nests blocks too deep for it to be asked:
    /// none of the marks of such words is drawn.
    fn of(text: &str) -> Option<Confirmed> {
        if text.lines().any(|line| nesting(line) > DEEPEST) {
            return None;
        }
        let mut options = ParseOptions::gfm();
        options.constructs.math_text = true;
        options.constructs.math_flow = true;
        let Ok(Ok(tree)) = crate::window_log::catch_quietly(AssertUnwindSafe(|| to_mdast(text, &options))) else { return None };
        let mut found = Confirmed::default();
        let mut open = vec![&tree];
        while let Some(node) = open.pop() {
            if let Some(at) = node.position().map(|at| at.start.offset..at.end.offset) {
                match node {
                    Node::Strong(_) => {
                        found.marks.insert((Mark::Bold, at.start, at.end));
                    }
                    Node::Emphasis(_) => {
                        found.marks.insert((Mark::Italic, at.start, at.end));
                    }
                    Node::Delete(_) => {
                        found.marks.insert((Mark::Strike, at.start, at.end));
                    }
                    Node::InlineCode(_) => {
                        found.marks.insert((Mark::Code, at.start, at.end));
                        found.code.push(at);
                    }
                    Node::Code(_) => {
                        found.blocks.push(at.clone());
                        found.code.push(at);
                    }
                    Node::Math(_) | Node::InlineMath(_) => found.code.push(at),
                    Node::Blockquote(_) => found.quotes.push(at),
                    Node::ListItem(_) => found.items.push(at),
                    Node::Link(_) => {
                        found.links.insert((at.start, at.end));
                    }
                    _ => {}
                }
            }
            open.extend(node.children().into_iter().flatten());
        }
        Some(found)
    }

    /// A quote can contain indented code or a fenced block with its own literal >. Only the leading marks
    /// that belong to actual levels of quoting are replaced by the bar.
    fn quote_prefix(&self, text: &str, lead: &Range<usize>) -> Option<Range<usize>> {
        let levels = self.quotes.iter().filter(|quote| quote.start < lead.end && lead.start < quote.end).count();
        let end = text[lead.clone()].match_indices('>').take(levels).last()?.0;
        Some(lead.start..lead.start + end + 1)
    }

    /// The line must begin an item. A dash in indented code can lie within an earlier item's full range.
    fn holds_item(&self, text: &str, lead: &Range<usize>) -> bool {
        self.items.iter().any(|item| item.start <= lead.start && lead.end <= item.end
            && text[item.start..lead.start].bytes().all(|b| matches!(b, b' ' | b'\t')))
    }

    /// Whether the reader finds the mark `span` where the grammar does. The underline is not Markdown (the Thread draws it from its tags), so it stands wherever it is not in code.
    fn confirms(&self, span: &prompt_marks::Span) -> bool {
        let whole = span.whole();
        match span.mark {
            Mark::Underline => !self.code.iter().any(|code| code.start <= whole.start && whole.end <= code.end),
            mark => self.marks.contains(&(mark, whole.start, whole.end)),
        }
    }
}

/// How many blocks nest at the start of `line`: quote marks and list markers, one after the other, with spaces between. Counting stops past `DEEPEST`.
fn nesting(line: &str) -> usize {
    let mut rest = line;
    let mut depth = 0;
    while depth <= DEEPEST {
        rest = rest.trim_start_matches([' ', '\t']);
        let bytes = rest.as_bytes();
        let stands_alone = |at: usize| matches!(bytes.get(at), None | Some(b' ' | b'\t'));
        let width = match bytes.first() {
            Some(b'>') => 1,
            Some(b'-' | b'*' | b'+') if stands_alone(1) => 1,
            Some(b'0'..=b'9') => {
                let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
                if matches!(bytes.get(digits), Some(b'.' | b')')) && stands_alone(digits + 1) { digits + 1 } else { 0 }
            }
            _ => 0,
        };
        if width == 0 {
            break;
        }
        rest = &rest[width..];
        depth += 1;
    }
    depth
}

/// What a stretch of words is drawn with, as a set: one bit for each of the looks a mark can give.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Ink(u8);

impl Ink {
    pub(super) const BOLD: Ink = Ink(1);
    pub(super) const ITALIC: Ink = Ink(1 << 1);
    pub(super) const UNDERLINE: Ink = Ink(1 << 2);
    pub(super) const STRIKE: Ink = Ink(1 << 3);
    /// Code inside a line: a small ground of its own behind the letters.
    pub(super) const CODE: Ink = Ink(1 << 4);
    pub(super) const LINK: Ink = Ink(1 << 5);
    /// A quote or list marker. The bar or dot occupies the original glyph's place, including its cursor stops.
    pub(super) const MARKER: Ink = Ink(1 << 6);
    const BITS: u8 = 7;

    /// Whether every look of `other` is in this set. Only the field that can draw them asks, and the tests.
    #[cfg(any(feature = "kit-styles", test))]
    pub(super) fn has(self, other: Ink) -> bool {
        self.0 & other.0 == other.0 && other.0 != 0
    }

    fn of(mark: Mark) -> Ink {
        match mark {
            Mark::Bold => Ink::BOLD,
            Mark::Italic => Ink::ITALIC,
            Mark::Underline => Ink::UNDERLINE,
            Mark::Strike => Ink::STRIKE,
            Mark::Code => Ink::CODE,
        }
    }
}

/// A stretch of the text and what it is drawn with. The runs of a text do not overlap, are in the order of the text, and one stands next to another only where their inks differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) range: Range<usize>,
    pub(super) ink: Ink,
}

/// A ground that is drawn behind whole lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// A block of code, fences included: every row of it from edge to edge.
    Block,
    /// A quoted line: a bar at the left edge of its rows.
    Quote,
    /// An unordered item's marker, or the stop after an explicit number.
    Bullet,
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Band {
    pub(super) range: Range<usize>,
    pub(super) shape: Shape,
}

/// A mark, or a link, seen from outside: what writes its beginning, its words and what writes its end. It is what a selection takes whole or not at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Group {
    pub(super) open: Range<usize>,
    pub(super) inner: Range<usize>,
    pub(super) close: Range<usize>,
}

/// What the field draws of a text, and what its offsets are by what is drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Styled {
    pub(super) runs: Vec<Run>,
    /// The characters that are not drawn, in the order of the text: apart from each other, never holding a line break.
    pub(super) hidden: Vec<Range<usize>>,
    pub(super) groups: Vec<Group>,
    pub(super) bands: Vec<Band>,
}

impl Styled {
    /// What the field draws of `text` in `look`. The text of the Markdown look, a text of nothing, one that is too long and a command that was typed (`!ls *.md`, `/model fast`: it runs as it
    /// stands, with every star in it) are drawn as they are. `tokens` are the places that the field draws as a piece of their own (the chips of a mention): the characters of a mark that
    /// stand in one are the piece's, so that mark is not a mark.
    pub(super) fn of(text: &str, look: Look, tokens: &[Range<usize>]) -> Styled {
        if look == Look::Markdown || text.is_empty() || text.len() > MOST || super::shell_line::typed_command(text) {
            return Styled::default();
        }
        let clear = |range: &Range<usize>| !tokens.iter().any(|token| token.start < range.end && range.start < token.end);
        let found = prompt_marks::found_in(text);
        // A text with no mark, no link, no quote, no item and no fence has nothing to draw, so the library is not asked about it.
        let nothing = found.spans.is_empty() && found.links.is_empty() && found.quotes.is_empty() && found.items.is_empty() && found.fenced.is_empty();
        let confirmed = if nothing { Some(Confirmed::default()) } else { Confirmed::of(text) };
        let Some(confirmed) = confirmed else { return Styled::default() };
        let mut hidden: Vec<Range<usize>> = Vec::new();
        let mut groups = Vec::new();
        let mut inks: Vec<(Range<usize>, Ink)> = Vec::new();
        for span in &found.spans {
            let inner = span.inner();
            if inner.is_empty() || !clear(&span.open) || !clear(&span.close) || !confirmed.confirms(span) {
                continue;
            }
            hidden.push(span.open.clone());
            hidden.push(span.close.clone());
            groups.push(Group { open: span.open.clone(), inner: inner.clone(), close: span.close.clone() });
            inks.push((inner, Ink::of(span.mark)));
        }
        for link in &found.links {
            let (open, close) = (link.whole.start..link.label.start, link.label.end..link.whole.end);
            if link.label.is_empty() || !clear(&open) || !clear(&close) || !confirmed.links.contains(&(link.whole.start, link.whole.end)) {
                continue;
            }
            hidden.push(open.clone());
            hidden.push(close.clone());
            groups.push(Group { open, inner: link.label.clone(), close });
            inks.push((link.label.clone(), Ink::LINK));
        }
        let mut bands = Vec::new();
        for quote in &found.quotes {
            let Some(prefix) = confirmed.quote_prefix(text, quote).filter(&clear) else { continue };
            inks.push((prefix, Ink::MARKER));
            let end = prompt_marks::line_end(text, quote.end);
            bands.push(Band { range: quote.start..end, shape: Shape::Quote });
        }
        for item in &found.items {
            if clear(item) && confirmed.holds_item(text, item) {
                // Keep the author's number. Both numbered forms (1. and 1)) get the same stop.
                let shape = if item.len() == 1 { Shape::Bullet } else { Shape::Stop };
                let mark = item.end - 1..item.end;
                inks.push((mark.clone(), Ink::MARKER));
                bands.push(Band { range: mark, shape });
            }
        }
        for block in &found.fenced {
            let Some(actual) = confirmed.blocks.iter().find(|at| block.open.contains(&at.start)) else { continue };
            let end = block.close.as_ref().map_or(block.code.end.max(block.open.end), |close| close.end);
            // Collapse only paired strokes. Keep the language and indentation editable, and every line break in
            // the field. Taking the entire block brings both fences back, just as selecting a bold phrase does.
            if let Some(close) = &block.close
                && actual.end == close.end
            {
                let strokes = |line: &Range<usize>| {
                    let words = text[line.clone()].trim_start_matches(' ');
                    let start = line.end - words.len();
                    start..start + words.bytes().take_while(|b| Some(b) == words.as_bytes().first()).count()
                };
                let (open, close) = (strokes(&block.open), strokes(close));
                if clear(&open) && clear(&close) {
                    hidden.push(open.clone());
                    hidden.push(close.clone());
                    groups.push(Group { inner: open.end..close.start, open, close });
                }
            }
            bands.push(Band { range: block.open.start..end, shape: Shape::Block });
        }
        bands.sort_by_key(|band| band.range.start);
        groups.sort_by_key(|group| (group.open.start, std::cmp::Reverse(group.close.end)));
        Styled { runs: runs_of(inks), hidden: apart(hidden), groups, bands }
    }

    /// Whether nothing is left out of the drawing, so that every offset is a place of its own.
    pub(super) fn is_plain(&self) -> bool {
        self.hidden.is_empty()
    }

    /// The hidden range that holds byte `at` between its first and its last byte: a place that no click and no letter can have.
    pub(super) fn inside(&self, at: usize) -> Option<Range<usize>> {
        let first = self.hidden.partition_point(|range| range.end <= at);
        self.hidden.get(first).filter(|range| range.start < at).cloned()
    }

    /// The offsets that stand at the same place as `at` once what is not drawn has no width: from the first byte of the characters that end at it, or hold it, to the last byte of
    /// those that begin at it, or hold it. An offset that has no such neighbour is a place of its own.
    pub(super) fn class(&self, at: usize) -> Range<usize> {
        let first = self.hidden.partition_point(|range| range.end < at);
        let (mut start, mut end) = (at, at);
        if let Some(range) = self.hidden.get(first) {
            if range.start < at {
                start = range.start;
            }
            if range.start <= at && at < range.end {
                end = range.end;
            }
        }
        start..end
    }

    /// The offset that a caret that stands inside a character that is not drawn goes to: the nearer edge of it, the first where both are as near.
    pub(super) fn out_of(&self, at: usize) -> usize {
        match self.inside(at) {
            Some(range) if range.end - at < at - range.start => range.end,
            Some(range) => range.start,
            None => at,
        }
    }

    /// Whether a key that moved the caret by one step of the field, from `before` to `now`, is sent again: the step ended inside what is not drawn, or at another offset of the place where
    /// it began. A key that moved nothing (the start or the end of the words) is not sent again.
    pub(super) fn hop_on(&self, before: usize, now: usize) -> bool {
        now != before && (self.inside(now).is_some() || self.class(now) == self.class(before))
    }

    /// A selection made of the words that are seen: each end goes in from the characters that are not drawn next to it, and a selection with no word in it is a caret. Where it takes
    /// all the words of a mark or of a link, it takes the characters that write them too, so that what is copied and what is cut is whole.
    pub(super) fn settled(&self, selection: Range<usize>) -> Range<usize> {
        if self.is_plain() || selection.is_empty() {
            return selection;
        }
        let mut start = match self.inside(selection.start) {
            Some(range) => range.end,
            None => selection.start,
        };
        let mut end = match self.inside(selection.end) {
            Some(range) => range.start,
            None => selection.end,
        };
        start = self.class(start).end;
        end = self.class(end).start;
        if start >= end {
            let at = self.class(selection.start).start;
            return at..at;
        }
        loop {
            let before = (start, end);
            for group in &self.groups {
                if start <= group.inner.start && group.inner.end <= end {
                    start = start.min(group.open.start);
                    end = end.max(group.close.end);
                }
            }
            if before == (start, end) {
                return start..end;
            }
        }
    }

    /// What Backspace (`back`) or Delete takes with the caret at `at`: the one letter that is seen next to it on that side, with the characters of the marks that it was the last letter of.
    /// Empty where there is no letter on that side.
    pub(super) fn cut(&self, text: &str, at: usize, back: bool) -> Range<usize> {
        let place = self.class(at);
        let letter = if back {
            if place.start == 0 {
                return 0..0;
            }
            edge_before(text, place.start)..place.start
        } else {
            if place.end >= text.len() {
                return text.len()..text.len();
            }
            place.end..edge_after(text, place.end)
        };
        let whole = self.settled(letter.clone());
        if whole.is_empty() { letter } else { whole }
    }
}

/// The ranges in order, with those that overlap or touch made one.
fn apart(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.retain(|range| range.start < range.end);
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match out.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => out.push(range),
        }
    }
    out
}

/// The runs of a set of stretches that may overlap: where several are over the same bytes the run has all their inks.
fn runs_of(inks: Vec<(Range<usize>, Ink)>) -> Vec<Run> {
    let mut events: Vec<(usize, u8, i32)> = Vec::with_capacity(inks.len() * 2);
    for (range, ink) in &inks {
        if range.is_empty() {
            continue;
        }
        for bit in 0..Ink::BITS {
            if ink.0 & (1 << bit) != 0 {
                events.push((range.start, bit, 1));
                events.push((range.end, bit, -1));
            }
        }
    }
    events.sort_unstable();
    let mut counts = [0i32; Ink::BITS as usize];
    let mut runs: Vec<Run> = Vec::new();
    let (mut at, mut next) = (0, 0);
    while next < events.len() {
        let place = events[next].0;
        let ink = Ink(counts.iter().enumerate().fold(0u8, |set, (bit, count)| if *count > 0 { set | (1 << bit) } else { set }));
        if ink != Ink::default() && at < place {
            match runs.last_mut() {
                Some(last) if last.ink == ink && last.range.end == at => last.range.end = place,
                _ => runs.push(Run { range: at..place, ink }),
            }
        }
        while next < events.len() && events[next].0 == place {
            counts[events[next].1 as usize] += events[next].2;
            next += 1;
        }
        at = place;
    }
    runs
}
