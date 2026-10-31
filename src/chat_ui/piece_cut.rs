//! Where a paragraph that is longer than a row is cut (b476, fix151). A row of the list holds at most `MOST_PIECE` bytes of words, and the place
//! where one ends is the place where the next begins, so it is chosen so that the two read as the words they were: not in the middle of a cluster
//! of letters that a person reads as one (a family of emoji, a flag, a letter with its accent: `graphemes`), not inside a span of code or a link,
//! which the library reads only whole, and not so that the next row begins with what makes a block of it (a list, a heading, a quotation, code),
//! which the library would read as one. Where none of this can be had the cut is the last whole cluster. The text is said whole and in order
//! whatever the cut is: the pieces are slices of it.

use crate::graphemes;

/// How far from where it opens a span of code or the words of a link are looked for their end: a span that is longer is plain words, and a mark
/// that opens a span that never closes costs this many bytes to be sure of that, never the rest of the text.
const MOST_SPAN: usize = 1024;

/// The same for what a link has after its words (`(` the address, and a title that may have spaces in it): an address has no space in it, and
/// a cut stands at a space, so what is far from the words cannot be in the way.
const MOST_ADDRESS: usize = 256;

/// How many bytes in all the spans of one piece may look ahead: text that is made of marks that never close is read for this much and then
/// left as it is, so that a million bytes of it cost a piece's share of the work each, not the square. A span that closes costs its own length.
const LOOK_AHEAD: usize = 32 * MOST_SPAN;

/// How many whole clusters the last resort goes back over, looking for a place where the next row can begin.
const BACK_OFF: usize = 16;

/// Where in `text` (which is longer than `most`) the piece that begins it ends: after at most `most` bytes, and never at 0. The place is the
/// first of these that the text has, looking from the end of the room that there is: after the last blank line of the second half of it (the
/// library puts a gap there anyway); at the last end of a line that is not inside a span and not followed by a line that stands in (a table is
/// cut between its rows, as it was); at the last space that is not inside a span and that the next words can follow; at a whole cluster.
pub(super) fn piece_end(text: &str, most: usize) -> usize {
    let reach = graphemes::head_bytes(text, most).len();
    // A cluster that is longer than a row (a run of marks with no letter) is torn at a character: a row has something in it.
    let end = if reach > 0 { reach } else { char_floor(text, most) };
    let window = &text[..end];
    let spans = spans_in(text, end);
    let inside = |cut: usize| {
        let before = spans.partition_point(|&(open, _)| open < cut);
        before > 0 && cut < spans[before - 1].1
    };
    // After a space or a line end a cluster begins, unless the char that comes next is one that goes with what is before it (an accent).
    let torn = |cut: usize| text.as_bytes().get(cut).is_some_and(|byte| !byte.is_ascii()) && !graphemes::is_edge(text, cut);
    if let Some(at) = window.rfind("\n\n")
        && at + 2 >= end / 2
        && !torn(at + 2)
    {
        return at + 2;
    }
    let mut upto = end;
    while let Some(at) = window[..upto].rfind('\n') {
        let cut = at + 1;
        if !begins_indented(&text[cut..]) && !inside(cut) && !torn(cut) {
            return cut;
        }
        upto = at;
    }
    let mut upto = end;
    while let Some(at) = window[..upto].rfind(' ') {
        let cut = at + 1;
        if !begins_a_block(&text[cut..]) && !inside(cut) && !torn(cut) {
            return cut;
        }
        upto = at;
    }
    let mut cut = end;
    for _ in 0..BACK_OFF {
        if !begins_a_block(&text[cut..]) && !inside(cut) {
            return cut;
        }
        match graphemes::head_bytes(&text[..cut], cut - 1).len() {
            0 => break,
            back => cut = back,
        }
    }
    end
}

/// The last place at or before `most` where a character begins.
fn char_floor(text: &str, most: usize) -> usize {
    let mut at = most.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// Whether the line that a row would begin with stands four columns in (a tab is four): the library reads a row that begins so as a block of code,
/// and fewer columns are nothing to it.
fn begins_indented(rest: &str) -> bool {
    let mut columns = 0;
    for byte in rest.bytes() {
        match byte {
            b' ' => columns += 1,
            b'\t' => columns += 4,
            _ => return false,
        }
        if columns >= 4 {
            return true;
        }
    }
    false
}

/// Whether `rest`, as the first line of a row, is more than words to the library: a blank in front of them, or a mark that makes a block of the
/// line (a list's `-` `+` `*` or `3.` `3)`, a heading's `#`, a quotation's `>`, a table's `|`, a fence of three ticks or tildes, a line of
/// `=` `-` `*` `_` that is a rule or the underline of a heading, a tag of HTML). In the middle of a line none of these is one: they are
/// words, and a cut that would make one of them the first of a row is not made there.
pub(super) fn begins_a_block(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    let Some(&first) = bytes.first() else { return false };
    // Only as much of a run as tells a rule from a mark is counted: a line of a million of them is read once, by whoever cuts it.
    let run = || bytes.iter().take(10).take_while(|&&byte| byte == first).count();
    let blank_after = |at: usize| bytes.get(at).is_none_or(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'));
    match first {
        b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'|' | b'<' => true,
        b'#' => run() <= 6 && blank_after(run()),
        b'-' | b'+' | b'*' => run() >= 3 || blank_after(1),
        b'_' | b'=' => run() >= 3,
        b'`' | b'~' => run() >= 3,
        b'0'..=b'9' => {
            let digits = bytes.iter().take(10).take_while(|byte| byte.is_ascii_digit()).count();
            digits <= 9 && matches!(bytes.get(digits), Some(b'.' | b')')) && blank_after(digits + 1)
        }
        _ => false,
    }
}

/// The spans of code and the links that begin in `text[..opens]`, each as `(from, to)`: a cut that falls after `from` and before `to` is inside
/// one. In the order they stand and not over one another. The ends of the spans are looked for a little past `opens` (`MOST_SPAN`), and a
/// mark that closes nothing in that room is no span.
pub(super) fn spans_in(text: &str, opens: usize) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let bytes = &bytes[..bytes.len().min(opens.saturating_add(MOST_SPAN))];
    let mut room = LOOK_AHEAD;
    let mut spans = Vec::new();
    let mut at = 0;
    while at < opens.min(bytes.len()) {
        let (end, step) = match bytes[at] {
            b'\\' => (None, 2),
            b'`' => {
                let run = bytes[at..].iter().take_while(|&&byte| byte == b'`').count();
                (code_end(bytes, at + run, run, &mut room), run)
            }
            b'[' => (link_end(bytes, at, &mut room), 1),
            b'!' if bytes.get(at + 1) == Some(&b'[') => (link_end(bytes, at + 1, &mut room), 2),
            _ => (None, 1),
        };
        match end {
            Some(end) => {
                spans.push((at, end));
                at = end;
            }
            None => at += step,
        }
    }
    spans
}

/// Where a span of code that is opened by `run` ticks, the words of which begin at `from`, ends: after the next run of exactly as many ticks
/// that comes before a blank line and within `MOST_SPAN` bytes. What is read is paid for out of `room`.
fn code_end(bytes: &[u8], from: usize, run: usize, room: &mut usize) -> Option<usize> {
    let limit = from.saturating_add(MOST_SPAN.min(*room)).min(bytes.len());
    let (mut at, mut found) = (from, None);
    while at < limit {
        match bytes[at] {
            b'`' => {
                // One tick more than the opener is counted, which tells a run of this size from a longer one.
                let ticks = bytes[at..].iter().take(run + 1).take_while(|&&byte| byte == b'`').count();
                at += ticks;
                if ticks == run {
                    found = Some(at);
                    break;
                }
            }
            b'\n' if bytes.get(at + 1) == Some(&b'\n') => break,
            _ => at += 1,
        }
    }
    *room -= at.min(limit).saturating_sub(from);
    found
}

/// Where the link (or the picture) whose words open at `open` (a `[`) ends, when it is one: the `]` that shuts them, with the brackets that are
/// in them counted, and a `(` straight after it; the end is after the first `)` of the address, which no space is in but the one that stands
/// before a title. Words with no address are no link here: a cut inside `[words]` does not undo anything. What is read is paid for out of `room`.
fn link_end(bytes: &[u8], open: usize, room: &mut usize) -> Option<usize> {
    let limit = open.saturating_add(MOST_SPAN.min(*room)).min(bytes.len());
    let (mut depth, mut at) = (0usize, open);
    let mut shut = None;
    while at < limit {
        match bytes[at] {
            b'\\' => at += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    shut = Some(at);
                    break;
                }
            }
            b'\n' if bytes.get(at + 1) == Some(&b'\n') => break,
            _ => {}
        }
        at += 1;
    }
    let mut reached = at.min(limit);
    let mut end = None;
    if let Some(shut) = shut.filter(|shut| bytes.get(shut + 1) == Some(&b'(')) {
        let stop = (shut + 2 + MOST_ADDRESS.min(room.saturating_sub(reached - open))).min(bytes.len());
        let mut at = shut + 2;
        while at < stop {
            match bytes[at] {
                b'\\' => at += 1,
                b')' => {
                    end = Some(at + 1);
                    break;
                }
                b'\n' if bytes.get(at + 1) == Some(&b'\n') => break,
                _ => {}
            }
            at += 1;
        }
        reached = at.min(stop);
    }
    *room -= reached.saturating_sub(open).min(*room);
    end
}
