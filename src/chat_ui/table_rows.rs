//! The rows of a table that have no pipe at the start, given one.
//!
//! GFM lets a table leave its outer pipes out, and some agents do (DeepSeek through dsh wrote `**Skill** | what it gives | when |`). The
//! parser behind the library's text view (markdown-rs 1.0.0) keeps such a table only when a row begins with a plain word. A row that
//! begins with `*`, `_`, a backtick, `$`, `~`, `#`, `>`, a list mark or a block of HTML, or with an `e`, an `i` or a `{` (it tries MDX
//! there, which is off, and drops the table with it), is cut off from the table: the head is drawn and the rows after it are one paragraph
//! with the pipes left in it. A head that begins so is no table at all. A pipe put at the start of every row mends each of these, and
//! nobody sees it, since the outer pipes are optional.
//!
//! This is one pure pass over a text, for the places where the window gives Markdown to the library (see `with_leading_pipes`). It only
//! ever adds `| ` at the start of a line, so what is in a cell, a code span or a fence is never touched, and a text with no table in it
//! comes back as it is. What it takes for a table is what the parser needs of one: a row, and under it a delimiter row of as many cells.
//! The table goes on over the lines under it that have a pipe in them, to a blank line or a line with none (`row_of` says which lines).

use super::code_blocks::{fence_close, fence_open};
use std::borrow::Cow;
use std::ops::Range;

/// `text` with a pipe at the start of each row of every table that has rows without one (the head, the delimiter row and the body rows),
/// and the very same text when it has none: the way of a paragraph with no pipe in it costs one look for a byte. A table that is
/// still being said is mended as far as it is there, so it grows by rows and does not turn between a table and a paragraph.
///
/// A row that has a pipe at its start (after up to three spaces) is as it was, and so is everything that is not a row: prose, a fenced
/// block, a table in a quotation (`> | a |`, whose words are mended after the marks are cut: `blocks` does it), the lines that stand
/// four spaces in or more (code). A table in a list item is mended where it stands up to three spaces in, and, with the rest of the item's
/// words, once `blocks` has cut the item.
pub(crate) fn with_leading_pipes(text: &str) -> Cow<'_, str> {
    pipes_added(text).map_or(Cow::Borrowed(text), Cow::Owned)
}

/// The text with the pipes, or none when it needs none (the owner of a `String` gets his own back with `unwrap_or`, no copy).
pub(super) fn pipes_added(text: &str) -> Option<String> {
    if !text.as_bytes().contains(&b'|') {
        return None;
    }
    let mut places: Vec<usize> = Vec::new();
    let mut state = State::Plain;
    let mut lines = lines_of(text).peekable();
    while let Some((start, line)) = lines.next() {
        // A line that ends a table is looked at again, as a line that is in none.
        loop {
            match state {
                State::Fenced(ref fence) => {
                    if fence_close(line, fence) {
                        state = State::Plain;
                    }
                }
                State::Table { columns, indent } => match row_of(line, columns, indent) {
                    Row::Piped => {}
                    Row::Bare(room) => places.push(start + room),
                    Row::End => {
                        state = State::Plain;
                        continue;
                    }
                },
                State::Plain => {
                    if let Some((fence, _)) = fence_open(line) {
                        state = State::Fenced(fence);
                    } else if let Some((columns, indent)) = lines.peek().and_then(|(_, next)| head_of(line, next)) {
                        if !line[indent..].starts_with('|') {
                            places.push(start + indent);
                        }
                        if let Some((next_start, next)) = lines.next() {
                            let room = indent_of(next).unwrap_or(0);
                            if !next[room..].starts_with('|') {
                                places.push(next_start + room);
                            }
                        }
                        state = State::Table { columns, indent };
                    }
                }
            }
            break;
        }
    }
    if places.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(text.len() + 2 * places.len());
    let mut from = 0;
    for place in places {
        out.push_str(&text[from..place]);
        out.push_str("| ");
        from = place;
    }
    out.push_str(&text[from..]);
    Some(out)
}

/// Whether `text` has a table in it, found as `pipes_added` finds one (a block of code holds none): the record of a slow frame (`slow_frames`) tells the row of a table from the row of
/// another paragraph by it, in the frames that were slow only.
pub(super) fn has_table(text: &str) -> bool {
    if !text.as_bytes().contains(&b'|') {
        return false;
    }
    let mut fenced: Option<String> = None;
    let mut lines = lines_of(text).peekable();
    while let Some((_, line)) = lines.next() {
        if let Some(fence) = &fenced {
            if fence_close(line, fence) {
                fenced = None;
            }
        } else if let Some((fence, _)) = fence_open(line) {
            fenced = Some(fence);
        } else if lines.peek().is_some_and(|(_, next)| head_of(line, next).is_some()) {
            return true;
        }
    }
    false
}

/// `text` cut where its tables are, as the places of the parts in order, each with whether it is a table: the words before a table, the table (the lines from its head to its
/// last row, found as `pipes_added` finds one), the words between it and the next, and the words after the last. A part of words has no blank line at either end and is not
/// empty; nothing is left out between the parts but those blank lines. `None` when the text has no table, which is the way of nearly every paragraph (one look for a byte).
///
/// The words of the column are set one view for each part (`code_blocks::prose_view_with`), because a table has a plate of its own that stands out of the edge of the words, and
/// the library lays a table inside the view that holds the words round it, where nothing but the table itself can be moved.
pub(super) fn cut_at_tables(text: &str) -> Option<Vec<(Range<usize>, bool)>> {
    if !text.as_bytes().contains(&b'|') {
        return None;
    }
    // The places of the tables, from the start of the head to the end of the last row.
    let mut tables: Vec<Range<usize>> = Vec::new();
    let (mut from, mut to) = (0, 0);
    let mut state = State::Plain;
    let mut lines = lines_of(text).peekable();
    while let Some((start, line)) = lines.next() {
        // A line that ends a table is looked at again, as a line that is in none.
        loop {
            match state {
                State::Fenced(ref fence) => {
                    if fence_close(line, fence) {
                        state = State::Plain;
                    }
                }
                State::Table { columns, indent } => match row_of(line, columns, indent) {
                    Row::Piped | Row::Bare(_) => to = start + line.len(),
                    Row::End => {
                        tables.push(from..to);
                        state = State::Plain;
                        continue;
                    }
                },
                State::Plain => {
                    if let Some((fence, _)) = fence_open(line) {
                        state = State::Fenced(fence);
                    } else if let Some((columns, indent)) = lines.peek().and_then(|(_, next)| head_of(line, next)) {
                        from = start;
                        // The delimiter row is a line of the table too.
                        if let Some((next_start, next)) = lines.next() {
                            to = next_start + next.len();
                        }
                        state = State::Table { columns, indent };
                    }
                }
            }
            break;
        }
    }
    if matches!(state, State::Table { .. }) {
        tables.push(from..to);
    }
    if tables.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(2 * tables.len() + 1);
    let mut taken = 0;
    for table in tables {
        push_words(&mut parts, text, taken..table.start);
        taken = table.end;
        parts.push((table, true));
    }
    push_words(&mut parts, text, taken..text.len());
    Some(parts)
}

/// The words of `place` in `text` as a part of `cut_at_tables`, without the line ends and the blank lines at either end of them, and none when nothing but those is there.
fn push_words(parts: &mut Vec<(Range<usize>, bool)>, text: &str, place: Range<usize>) {
    let words = &text[place.clone()];
    // The blank lines at the start are skipped whole, so that the first line of the words keeps the spaces that it stands in; the end is cut after the last letter.
    let mut start = 0;
    for line in words.split_inclusive('\n') {
        if !line.trim().is_empty() {
            break;
        }
        start += line.len();
    }
    let kept = words[start..].trim_end();
    if !kept.is_empty() {
        parts.push((place.start + start..place.start + start + kept.len(), false));
    }
}

/// Where the pass is in the text.
enum State {
    /// In no table and no block of code.
    Plain,
    /// In a block of code that this fence opened: nothing in it is looked at.
    Fenced(String),
    /// In a table of this many columns, whose head stands this many spaces in.
    Table { columns: usize, indent: usize },
}

/// What a line is in a table.
enum Row {
    /// A row that begins with a pipe already.
    Piped,
    /// A row that does not, and the room (spaces) in front of where its pipe goes.
    Bare(usize),
    /// Not a row: the table is over.
    End,
}

/// The lines of a text with the place of each, and each without its line end (`\n` or `\r\n`). What a lone `\r` is, is the library's
/// business and not this pass's: it is no line end here, and a pipe is only ever put at the start of a line that this pass found.
fn lines_of(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut start = 0;
    std::iter::from_fn(move || {
        if start >= text.len() {
            return None;
        }
        let rest = &text[start..];
        let (line, taken) = match rest.find('\n') {
            Some(end) => (&rest[..end], end + 1),
            None => (rest, rest.len()),
        };
        let at = start;
        start += taken;
        Some((at, line.strip_suffix('\r').unwrap_or(line)))
    })
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// How many spaces a row may stand in: up to three, with no tab after them (four columns in is code, which no row is).
fn indent_of(line: &str) -> Option<usize> {
    let spaces = line.bytes().take_while(|byte| *byte == b' ').count();
    (spaces <= 3 && line.as_bytes().get(spaces) != Some(&b'\t')).then_some(spaces)
}

/// How the parser counts a row's cells, and whether the row has a pipe of its own that splits them. It reads the row as words and
/// pipes: a pipe splits, unless a backslash is before it (`\|`, and `\\` is a backslash that does not hide the next); blanks only part
/// words; every word or pipe but the first is a cell when a pipe stood before it, so a pipe at the end is no cell.
struct Tally {
    cells: usize,
    /// Words and pipes, and one more when the row begins with a word: a row of one pipe, or none, is no row.
    weight: usize,
    pipes: usize,
}

fn tally(row: &str) -> Tally {
    let bytes = row.as_bytes();
    let (mut at, mut cells, mut weight, mut pipes) = (0, 0, 0, 0);
    let (mut seen, mut first) = (false, true);
    loop {
        while bytes.get(at).is_some_and(|byte| is_blank(*byte)) {
            at += 1;
        }
        let Some(&byte) = bytes.get(at) else { break };
        let pipe = byte == b'|';
        if first {
            // A row that begins with a word counts that word for two, and has a cell to begin with.
            first = false;
            seen = !pipe;
            weight += usize::from(!pipe);
        }
        weight += 1;
        if seen {
            seen = false;
            cells += 1;
        }
        if pipe {
            pipes += 1;
            seen = true;
            at += 1;
        } else {
            while let Some(&byte) = bytes.get(at).filter(|byte| !is_blank(**byte) && **byte != b'|') {
                at += if byte == b'\\' && matches!(bytes.get(at + 1), Some(b'\\' | b'|')) { 2 } else { 1 };
            }
        }
    }
    Tally { cells, weight, pipes }
}

/// The cells of a delimiter row (`| --- | :-: |`, `---|---`): in each a dash or more with a colon at either end, parted by pipes, a
/// pipe at either end of the row if it likes, blanks anywhere round them. It needs a pipe or a colon, as the parser has it (a row of
/// dashes alone is a rule or the underline of a heading, and `:--` with no pipe is the delimiter row of a table of one column), and it is
/// no row if it is a list item (`- | -`): that is what the line is then.
fn delimiter_cells(line: &str) -> Option<usize> {
    let row = &line[indent_of(line)?..];
    let bytes = row.as_bytes();
    if bytes.first() == Some(&b'-') && bytes.get(1).is_some_and(|byte| is_blank(*byte)) {
        return None;
    }
    let skip = |at: &mut usize| {
        while bytes.get(*at).is_some_and(|byte| is_blank(*byte)) {
            *at += 1;
        }
    };
    let (mut at, mut cells) = (0, 0);
    let mut marked = bytes.first() == Some(&b'|');
    at += usize::from(marked);
    loop {
        skip(&mut at);
        let colon = bytes.get(at) == Some(&b':');
        at += usize::from(colon);
        marked |= colon;
        let dashes = bytes[at..].iter().take_while(|byte| **byte == b'-').count();
        if dashes == 0 {
            return None;
        }
        at += dashes;
        let colon = bytes.get(at) == Some(&b':');
        at += usize::from(colon);
        marked |= colon;
        cells += 1;
        skip(&mut at);
        match bytes.get(at) {
            None => break,
            Some(b'|') => {
                marked = true;
                at += 1;
                skip(&mut at);
                if at == bytes.len() {
                    break;
                }
            }
            Some(_) => return None,
        }
    }
    marked.then_some(cells)
}

/// Whether a row begins as another block does, with the mark of a quotation or of a list item: its words are then that block's, and not a
/// table's head. (A row of the body that begins so is another matter, `row_of` has it: it has the table's cells or it is not a row.)
fn begins_a_block(row: &str) -> bool {
    let bytes = row.as_bytes();
    let blank_after = |at: usize| bytes.get(at).is_none_or(|byte| is_blank(*byte));
    match bytes.first() {
        Some(b'>') => true,
        Some(b'-' | b'+' | b'*') => blank_after(1),
        Some(digit) if digit.is_ascii_digit() => {
            let end = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
            end <= 9 && matches!(bytes.get(end), Some(b'.' | b')')) && blank_after(end + 1)
        }
        _ => false,
    }
}

/// The columns of the table whose head is `line`, when `next` is its delimiter row, and how far in the head stands: the head is a row of as
/// many cells as the delimiter row has, and the parser wants more than a lone pipe in it. A head may begin with a `#` (`# | Name | Value`,
/// the column of numbers), which the parser reads as a heading: it is a table with the pipe, and nothing is a table without it.
fn head_of(line: &str, next: &str) -> Option<(usize, usize)> {
    let columns = delimiter_cells(next)?;
    let indent = indent_of(line)?;
    let row = &line[indent..];
    if begins_a_block(row) {
        return None;
    }
    let head = tally(row);
    (head.weight > 1 && head.cells == columns).then_some((columns, indent))
}

/// Whether a row opens a block of its own, at which the parser ends a table as it does at a blank line: a quotation, a list item, a
/// heading or a fence.
fn opens_a_block(row: &str) -> bool {
    let hashes = row.bytes().take_while(|byte| *byte == b'#').count();
    let heading = (1..=6).contains(&hashes) && row.as_bytes().get(hashes).is_none_or(|byte| is_blank(*byte));
    begins_a_block(row) || heading || fence_open(row).is_some()
}

/// What a line is in a table of `columns` columns whose head stands `indent` spaces in. A row with a pipe at its start is one. A row
/// without is one when it has a pipe of its own, and then one row more of the table, whatever its cells are (a row may have fewer than
/// the head, or more, and the parser keeps such a row when it begins with a plain word: a table is not to fall apart at the first row
/// that is not so tidy). The exception is a line that opens a block of its own (`opens_a_block`): it is a row only when it has the cells
/// of the table, since a list item under a table that has a pipe in its words is more likely a list item. A line with no pipe is not a
/// row, nor is a blank one: the table ends there, as it does at a line that stands four spaces in or more, and at a line that stands in
/// less than the head (it has left the list item that the table is in).
fn row_of(line: &str, columns: usize, indent: usize) -> Row {
    let Some(room) = indent_of(line).filter(|room| *room >= indent) else { return Row::End };
    let row = &line[room..];
    if row.starts_with('|') {
        return Row::Piped;
    }
    let tallied = tally(row);
    if tallied.pipes > 0 && (tallied.cells == columns || !opens_a_block(row)) { Row::Bare(room) } else { Row::End }
}

/// The most letters that a short cell has, and the most words: a date (`2026-11-05`, `Nov 5, 2026`), a hash (a commit's seven, a digest's
/// forty or sixty-four), a number with its unit (`12.5 MB`), a name or a path. A cell of more words is a sentence, and a sentence wraps.
const SHORT_LETTERS: usize = 64;
const SHORT_WORDS: usize = 4;

/// Whether `text` has a table in it and every cell of every table in it is a short one (`SHORT_LETTERS`, `SHORT_WORDS`). Such a table is a grid
/// that is read cell by cell, and a cell that wraps (`2026-11-` over `05`, a hash over three lines) is a cell that is misread: it is set with each
/// cell on one line and scrolls sideways where the pane is narrower than it is (`code_blocks::prose_style_for`). One sentence in one cell makes
/// the table a table of prose, which has to wrap, and the text is set as it always was. A table is found as `pipes_added` finds one, and one in a
/// block of code is none.
pub(crate) fn all_cells_short(text: &str) -> bool {
    if !text.as_bytes().contains(&b'|') {
        return false;
    }
    let mut tables = 0;
    let mut state = State::Plain;
    let mut lines = lines_of(text).peekable();
    while let Some((_, line)) = lines.next() {
        // A line that ends a table is looked at again, as a line that is in none.
        loop {
            match state {
                State::Fenced(ref fence) => {
                    if fence_close(line, fence) {
                        state = State::Plain;
                    }
                }
                State::Table { columns, indent } => match row_of(line, columns, indent) {
                    Row::Piped | Row::Bare(_) => {
                        if !cells_are_short(line) {
                            return false;
                        }
                    }
                    Row::End => {
                        state = State::Plain;
                        continue;
                    }
                },
                State::Plain => {
                    if let Some((fence, _)) = fence_open(line) {
                        state = State::Fenced(fence);
                    } else if let Some((columns, indent)) = lines.peek().and_then(|(_, next)| head_of(line, next)) {
                        if !cells_are_short(line) {
                            return false;
                        }
                        // The delimiter row has no words in it.
                        lines.next();
                        tables += 1;
                        state = State::Table { columns, indent };
                    }
                }
            }
            break;
        }
    }
    tables > 0
}

/// Whether every cell of a row of a table is short. The pipes at the edges of the row are no cells, and a pipe with a backslash before it is
/// a letter of its cell and no edge of it.
fn cells_are_short(row: &str) -> bool {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let bytes = row.as_bytes();
    let mut start = 0;
    for at in 0..=bytes.len() {
        if at == bytes.len() || (bytes[at] == b'|' && (at == 0 || bytes[at - 1] != b'\\')) {
            let cell = row[start..at].trim();
            if cell.chars().count() > SHORT_LETTERS || cell.split_whitespace().count() > SHORT_WORDS {
                return false;
            }
            start = at + 1;
        }
    }
    true
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod grid_tests;
#[cfg(test)]
mod cuts_tests;
#[cfg(test)]
mod cells_tests;
