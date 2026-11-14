//! Math in an answer (build227, L1). The library that sets the Markdown of an answer reads `$x$` and `$$x$$` as math, has nothing that draws it, and gives back
//! the source of it between its dollar signs: an answer about a formula came out as the characters of a TeX line that a person has to read through. Two places take
//! it up before the library sees the words:
//!
//! - display math, `$$` on a line of its own (or `$$ x $$` as the whole of a line) closed by a line that ends in `$$`, is the block of code that a fence of `math`
//!   makes (`Block::Code` with the language `math`, which `code_view` draws as a labelled card), so a formula has the one look that a fence of it already has (`display`);
//! - math in a line, `$x$`, is code in ticks (`inline`): the quiet look that the window has for what is not words.
//!
//! A dollar sign is money, a shell variable or a process number far more often than it is math, so a pair is math only where the rule of TeX in Markdown
//! holds: the `$` that opens is followed by a mark and not by a blank, the one that closes follows a mark and is not followed by a digit (`$5 and $10` is money). A `$`
//! that cannot close and can open is the start of a new pair. Nothing is touched where the text is code (a fenced block, an indented one, a span in ticks), nor in the
//! destination of a link, an address on its own or in angle brackets, a tag with its attributes, or after a backslash.

use super::angles;
use super::math_draw;
use super::math_layout;
use gpui_kit::SharedString;
use std::borrow::Cow;
use std::iter::Peekable;
use std::str::Lines;

/// How many lines a display formula may run over before the `$$` that opened it is read as words: a `$$` that is never closed must not take the rest of an answer.
pub(super) const MOST_DISPLAY: usize = 80;

/// `inline_typeset` for words that are held as a `SharedString`: the very string where no formula was found (the library knows the same allocation again at the next
/// frame and reads it no more), and a new one where one was. A formula that is read whole and is short is marked for the plugin of typeset math (`math_draw::with_math`).
pub(super) fn shared_typeset(words: SharedString) -> SharedString {
    let set = match inline_typeset(&words) {
        Cow::Borrowed(_) => None,
        Cow::Owned(set) => Some(set),
    };
    set.map_or(words, SharedString::from)
}

/// `words` with each formula that stands in a line set as code: the dollar signs go and the formula stands in ticks. Words with no formula are given back as they are.
pub(super) fn inline(words: &str) -> Cow<'_, str> {
    set_formulas(words, false)
}

/// `inline` for a view that has the plugin of typeset math: a formula that is read whole (`math_tex`) and is short enough for a line (`math_draw::MOST_INLINE`) is a code
/// span that begins with `math_draw::MARK` and holds the writer's own span, dollar signs and all, which the plugin takes and draws; `\(` and `\)` are a formula's marks
/// here too, and only where it is typeset (a pair that is not is left in the words as it was). Every other formula is the code span that `inline` makes.
pub(super) fn inline_typeset(words: &str) -> Cow<'_, str> {
    set_formulas(words, true)
}

fn set_formulas(words: &str, typeset: bool) -> Cow<'_, str> {
    if !words.contains('$') && !(typeset && words.contains("\\(")) {
        return Cow::Borrowed(words);
    }
    let mut formulas = Vec::new();
    angles::prose_lines(words, |from, end, span, budget| line(words, from, end, span, budget, &mut formulas, typeset));
    if formulas.is_empty() {
        return Cow::Borrowed(words);
    }
    let mut out = String::with_capacity(words.len());
    let mut at = 0;
    for Formula { open, close, size } in formulas {
        out.push_str(&words[at..open]);
        out.push('`');
        if typeset && fits(&words[open + size..close - size]) {
            out.push(math_draw::MARK);
            out.push_str(&words[open..close]);
        } else {
            out.push_str(&words[open + size..close - size]);
        }
        out.push('`');
        at = close;
    }
    out.push_str(&words[at..]);
    Cow::Owned(out)
}

/// The formula of the display block that `line` opens, and how many lines of `rest` (the lines after it) it takes up with it; none where `line` opens no block of display
/// math. A block is `$$` and then the formula over one line or more, closed by a line that ends in `$$` (and holds no blank line); the whole of it on one line is a block too.
pub(super) fn display(line: &str, rest: &Peekable<Lines<'_>>) -> Option<(String, usize)> {
    let (columns, text) = angles::indent_of(line);
    if columns > 3 {
        return None;
    }
    let body = text.strip_prefix("$$")?;
    if let Some(inner) = body.trim_end().strip_suffix("$$") {
        let inner = inner.trim();
        return (!inner.is_empty() && !inner.contains("$$")).then(|| (inner.to_string(), 0));
    }
    if body.contains("$$") {
        return None;
    }
    let mut formula: Vec<&str> = Vec::new();
    if !body.trim().is_empty() {
        formula.push(body.trim());
    }
    for (taken, next) in rest.clone().take(MOST_DISPLAY).enumerate() {
        let next = next.trim();
        if next.is_empty() {
            return None;
        }
        if let Some(head) = next.strip_suffix("$$") {
            let head = head.trim();
            if head.contains("$$") {
                return None;
            }
            if !head.is_empty() {
                formula.push(head);
            }
            return (!formula.is_empty()).then(|| (formula.join("\n"), taken + 1));
        }
        if next.contains("$$") {
            return None;
        }
        formula.push(next);
    }
    None
}

/// A formula of a line: the place of its first `$`, the place after its last one, and how many dollar signs stand at each end (one or two).
struct Formula {
    open: usize,
    close: usize,
    size: usize,
}

/// Reads one line of `words` from `from` to `end`, passing over what is code or an address, and takes up the formulas that stand in it. `span` is the length of the ticks
/// of a code span that is open from an earlier line of the paragraph, as `angles` keeps it.
fn line(words: &str, from: usize, end: usize, span: &mut Option<usize>, budget: &mut usize, out: &mut Vec<Formula>, typeset: bool) {
    let bytes = words.as_bytes();
    let mut i = from;
    // The dollar signs that may open a formula in this line: where they stand and how many.
    let mut open: Option<(usize, usize)> = None;
    while i < end {
        if let Some(size) = *span {
            match angles::find_ticks(bytes, i, end, size) {
                Some(after) => {
                    *span = None;
                    i = after;
                }
                None => return,
            }
            continue;
        }
        match bytes[i] {
            // A pair of `\(` and `\)`, where formulas are typeset and no dollar sign is open before it.
            b'\\' if typeset && open.is_none() && bytes.get(i + 1) == Some(&b'(') => i = parens(bytes, words, i, end, out),
            // An escaped character: not a dollar sign that opens a formula and not a tick that opens a span.
            b'\\' => i += 2,
            b'`' => {
                // Code between the dollar signs is no formula.
                open = None;
                let size = angles::ticks_at(bytes, i);
                let after = i + size;
                match angles::find_ticks(bytes, after, end, size) {
                    Some(closed) => i = closed,
                    None if angles::closes_later(words, end, size, budget) => {
                        *span = Some(size);
                        return;
                    }
                    None => i = after,
                }
            }
            b'<' => i = after_markup(bytes, i, end),
            b']' if bytes.get(i + 1) == Some(&b'(') => i = after_destination(bytes, i + 1, end),
            b'h' | b'H' | b'w' | b'W' if starts_address(bytes, i, from) => i = after_address(bytes, i, end),
            b'$' => i = dollars(bytes, i, from, end, &mut open, out),
            _ => i += 1,
        }
    }
}

/// Whether a formula is read whole and is short enough to stand in a line of words.
fn fits(formula: &str) -> bool {
    math_layout::inline_width(formula).is_some_and(|width| width <= math_draw::MOST_INLINE)
}

/// The pair of `\(` and `\)` that begins at `at`, taken up as a formula where it is typeset and passed over where it is not, so that words that merely hold a `\(`
/// are given back as they were. A tick before the `\)` is no formula. The place after what was passed over.
fn parens(bytes: &[u8], words: &str, at: usize, end: usize, out: &mut Vec<Formula>) -> usize {
    let mut i = at + 2;
    while i + 1 < end {
        match bytes[i] {
            b'`' => return at + 2,
            b'\\' if bytes[i + 1] == b')' => {
                let inner = &words[at + 2..i];
                if !inner.trim().is_empty() && fits(inner) {
                    out.push(Formula { open: at, close: i + 2, size: 2 });
                }
                return i + 2;
            }
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    at + 2
}

/// Reads the run of dollar signs at `at`: it closes the formula that is open when it is as long as the one that opened it, follows a mark and is not followed by a digit; it
/// opens one when a mark follows it. Returns the place after the run.
fn dollars(bytes: &[u8], at: usize, from: usize, end: usize, open: &mut Option<(usize, usize)>, out: &mut Vec<Formula>) -> usize {
    let run = bytes[at..end].iter().take_while(|byte| **byte == b'$').count();
    let after = at + run;
    if run > 2 {
        *open = None;
        return after;
    }
    let can_open = after < end && !bytes[after].is_ascii_whitespace();
    let can_close = at > from && !bytes[at - 1].is_ascii_whitespace() && !(after < end && bytes[after].is_ascii_alphanumeric());
    match *open {
        Some((start, size)) if size == run && start + size < at && can_close => {
            out.push(Formula { open: start, close: after, size });
            *open = None;
        }
        _ => *open = can_open.then_some((at, run)),
    }
    after
}

/// The place after the markup that begins at `at` (a `<`): an address in angle brackets or a tag with its attributes, where the dollar signs are not math. One place after
/// the `<` where there is neither.
fn after_markup(bytes: &[u8], at: usize, end: usize) -> usize {
    if let Some(after) = address_in_brackets(bytes, at, end) {
        return after;
    }
    if angles::tag_at(bytes, at).is_some()
        && let Some(close) = bytes[at..end].iter().position(|byte| *byte == b'>')
    {
        return at + close + 1;
    }
    at + 1
}

/// The place after `<scheme:address>` that begins at `at`, if one does.
fn address_in_brackets(bytes: &[u8], at: usize, end: usize) -> Option<usize> {
    let rest = &bytes[at + 1..end];
    let scheme = rest.iter().take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-')).count();
    if !(2..=32).contains(&scheme) || !rest[0].is_ascii_alphabetic() || rest.get(scheme) != Some(&b':') {
        return None;
    }
    let body = &rest[scheme + 1..];
    let stop = body.iter().position(|byte| byte.is_ascii_whitespace() || matches!(byte, b'<' | b'>'))?;
    (body[stop] == b'>').then_some(at + 1 + scheme + 1 + stop + 1)
}

/// The place after the destination of a link whose `(` stands at `open`: to the `)` that closes it, with the pairs of brackets inside it kept. One place after the `(`
/// where it never closes in the line.
fn after_destination(bytes: &[u8], open: usize, end: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < end {
        match bytes[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    open + 1
}

/// Whether an address on its own (`https://...`, `www....`) begins at `at`: at the start of a word.
fn starts_address(bytes: &[u8], at: usize, from: usize) -> bool {
    if at > from && bytes[at - 1].is_ascii_alphanumeric() {
        return false;
    }
    let rest = &bytes[at..];
    [&b"http://"[..], b"https://", b"www."].iter().any(|start| rest.len() >= start.len() && rest[..start.len()].eq_ignore_ascii_case(start))
}

/// The place after the address on its own that begins at `at`: to the next blank or `<`.
fn after_address(bytes: &[u8], at: usize, end: usize) -> usize {
    bytes[at..end].iter().position(|byte| byte.is_ascii_whitespace() || *byte == b'<').map_or(end, |stop| at + stop)
}
