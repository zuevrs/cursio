//! The answer that is being written, where it stops inside a mark (`b2042`; the way of MonoCode's `mend_stream`).
//!
//! An agent's words come in pieces, and a piece may end in the middle of a mark: `the **very`, a lone backtick, `[the docs](https://exam`. Markdown reads
//! a mark that is not closed as the letters that it is made of, so the answer showed a raw `**` or a backtick, and `](https://exam` with half an address,
//! until the rest came and the line turned into bold, code or a link: a flash of the syntax at the end of every answer that has any. What is in view of an
//! answer that is being said (`code_blocks::ensure_said`, while `SaidStore::held`) is mended here for the view alone: the marks that are open at its end are
//! closed (`the **very**`), a mark that has just been typed and has nothing after it is not shown, and an address that is not whole is not shown (`the docs`), as long as it can be an address
//! (`address_goes_on`: words that go on after `](` are words, and are in view).
//! What is stored, copied and found is never mended: the text of the answer is what the agent said, and when it has said all of it nothing is mended any more.
//!
//! Only the last paragraph can be open (the lines after the last blank line that stands outside a code fence); a code fence that is not closed is the code
//! block that is drawn as its source while it is written (`open_at`), and is left to that. The marks that are read are `**`, `*` and `~~` where they open a word
//! (not `a*b` or `src/*.rs`), and the backtick: an underscore is the letter of too many names (`_config.yml`) to be told apart from emphasis by its start.
//!
//! What is not yet what it will be is left out of view too (`unformed`): the words of a link whose address has not begun (`[the notes of the`: the bracket was a raw character and the
//! words moved by it when the address came), the mark of a block that has no word yet (`1.`, `-`, `##`: a paragraph of its own for a frame and then the first item of a list, a row of the
//! Thread that went up by a line and down again) and the header of a table that has no line under it that says it is one. They come whole with their first word or their next line.

/// `shown` with the marks that are open at its end closed, or none where nothing is open (the common case: nothing is made).
pub(super) fn mend(shown: &str) -> Option<String> {
    let start = last_paragraph(shown)?;
    let tail = &shown[start..];
    let kept = &tail[..unformed(tail)];
    match close_marks(kept) {
        Some(mended) => Some(format!("{}{}", &shown[..start], mended)),
        None if kept.len() < tail.len() => Some(format!("{}{}", &shown[..start], kept)),
        None => None,
    }
}

/// How much of the last paragraph is formed: the bytes of `tail` that a person is shown. What follows is not what it will be yet (see the head of this file): the words of a link that has no
/// address, the mark of a block that has no word, the header of a table that has no delimiter row. The text that is kept, copied and found is never cut: this is for the view alone.
fn unformed(tail: &str) -> usize {
    let cut = scan(tail).bracket.unwrap_or(tail.len());
    let kept = &tail[..cut];
    if let Some(table) = unformed_table(kept) {
        return table;
    }
    let body = kept.trim_end_matches([' ', '\t']);
    let line = body.rfind('\n').map_or(0, |at| at + 1);
    if is_bare_block_mark(&body[line..]) { line } else { cut }
}

/// Whether a line is the mark of a block and nothing else: a bullet, a number with or without its dot or bracket (`1` is the start of `1.`: it is held with it, or the line would be a
/// paragraph for a frame and then the first item of a list), one to six hashes, a quotation mark.
fn is_bare_block_mark(line: &str) -> bool {
    let line = line.trim_start_matches(' ');
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    matches!(line, "-" | "+" | "*" | ">")
        || (!line.is_empty() && line.len() <= 6 && line.bytes().all(|b| b == b'#'))
        || ((1..=9).contains(&digits) && (line.len() == digits || (line.len() == digits + 1 && matches!(line.as_bytes()[digits], b'.' | b')'))))
}

/// Where a table's header begins when `tail` is a header that has no delimiter row under it yet, or the first marks of one (`|--`): the paragraph that is only a line that begins with a bar, or
/// that line and a line of marks that do not make a delimiter of as many cells as the header has. None where the paragraph is anything else, and where the delimiter is whole.
fn unformed_table(tail: &str) -> Option<usize> {
    let mut lines = tail.split('\n');
    let header = lines.next()?;
    if !header.trim_start_matches(' ').starts_with('|') {
        return None;
    }
    match (lines.next(), lines.next()) {
        (None, _) => Some(0),
        (Some(under), None) => {
            let under = under.trim();
            let marks = under.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
            let cells = |line: &str| line.trim().trim_matches('|').split('|').count();
            (marks && (under.is_empty() || !under.ends_with('|') || cells(under) < cells(header))).then_some(0)
        }
        _ => None,
    }
}

/// Where the last paragraph of `text` begins, as a byte place: after the last blank line or the end of the last fence that stands outside a fence. None where
/// the text ends inside a fence, which is a block of code and no prose.
fn last_paragraph(text: &str) -> Option<usize> {
    let mut fence: Option<(u8, usize)> = None;
    let mut start = 0;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let next = at + line.len();
        let trimmed = line.trim_start_matches(' ');
        let marker = trimmed.as_bytes().first().copied().unwrap_or(0);
        let width = trimmed.bytes().take_while(|b| *b == marker).count();
        let is_fence = line.len() - trimmed.len() <= 3 && matches!(marker, b'`' | b'~') && width >= 3;
        match fence {
            Some((opened, count)) => {
                if is_fence && marker == opened && width >= count && trimmed[width..].trim().is_empty() {
                    fence = None;
                    start = next;
                }
            }
            None if is_fence => fence = Some((marker, width)),
            None if line.trim().is_empty() => start = next,
            None => {}
        }
        at = next;
    }
    fence.is_none().then_some(start)
}

/// Whether a line begins a block of its own (a list item, a quotation, a heading): what was left open in the line before does not reach into it.
fn begins_block(line: &str) -> bool {
    let line = line.trim_start_matches(' ');
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    line.starts_with("- ")
        || line.starts_with("+ ")
        || line.starts_with("* ")
        || line.starts_with('>')
        || line.starts_with('#')
        || ((1..=9).contains(&digits) && matches!(line.as_bytes().get(digits), Some(b'.' | b')')) && line[digits + 1..].starts_with(' '))
}

/// Whether a mark may open after `previous`: at the start, after a space, or after a sign that opens (a bracket, a quotation mark, a dash, a colon).
fn may_open_after(previous: Option<char>) -> bool {
    previous.is_none_or(|ch| ch.is_whitespace() || "([{\"'\u{201c}\u{2018}\u{2014}\u{2013}-:;,".contains(ch))
}

/// Whether the word that begins `rest` (what follows an underscore that begins a word) is the name of a file or of an item and no words under a mark: it has a dot, a slash or another underscore
/// in it (`_config.yml`, `_private/mod.rs`, `__init__.py`). What ends the word is not read: the closing underscores of a mark and the signs after them.
fn names_a_file(rest: &str) -> bool {
    let word = rest.split_whitespace().next().unwrap_or("");
    let word = word.trim_end_matches(|ch: char| !ch.is_alphanumeric());
    word.contains(['.', '/', '\\', '_'])
}

/// The most of a paragraph that the words of a link that is not whole are held back for (`Open::bracket`): a `[` that stands farther back than this is a character of the text, as in `the range [0, 10)`.
const MOST_LINK_TEXT: usize = 80;

/// The most that an address that does not end yet is waited for: what follows `](` and is longer than this is words, as an address is a few hundred characters at the most.
const MOST_ADDRESS: usize = 400;

/// Whether `after`, what follows the `](` of a link and has no closing bracket in it yet, can still be the address of one: it is not longer than an address is, it has no line break in it, and it has
/// no white space in it that is not followed by the quotation of a title (an address has none, and a text that goes on in words after `](` is the text of a paragraph, not an address that is
/// waited for: everything after it would be left out of view until a bracket came, which may be never).
fn address_goes_on(after: &str) -> bool {
    if after.len() > MOST_ADDRESS || after.contains('\n') {
        return false;
    }
    if after.starts_with('<') {
        return true;
    }
    match after.find(char::is_whitespace) {
        None => true,
        Some(space) => after[space..].trim_start().chars().next().is_none_or(|next| matches!(next, '"' | '\'' | '(')),
    }
}

/// Whether the `[` at `at` can begin the words of a link: it stands where a mark may open, and the character after it is not a space (`- [ ] a task` is a box, `a[0]` an index).
fn opens_link(tail: &str, at: usize) -> bool {
    may_open_after(tail[..at].chars().next_back()) && tail[at + 1..].chars().next().is_none_or(|next| !next.is_whitespace())
}

/// What is open at the end of a paragraph.
#[derive(Default)]
struct Open<'a> {
    /// The marks of emphasis that were opened and not closed, the innermost last.
    marks: Vec<&'a str>,
    /// The width of the backtick run that opened a span of code that goes on.
    code: Option<usize>,
    /// The `[` of a link and the `]` before an address that does not end: the address is not whole yet.
    link: Option<(usize, usize)>,
    /// Where a mark that was just typed begins, with nothing after it: it has nothing to be about yet.
    dangling: Option<usize>,
    /// The `[` that begins the words of a link that has no address yet: one that nothing has closed, or whose `]` is the last character (the `(` may come next), within `MOST_LINK_TEXT`.
    bracket: Option<usize>,
}

fn scan(tail: &str) -> Open<'_> {
    let mut open = Open::default();
    let mut brackets: Vec<usize> = Vec::new();
    let mut at = 0;
    'lines: for line in tail.split_inclusive('\n') {
        if open.code.is_none() && begins_block(line) {
            open.marks.clear();
        }
        let line_at = at;
        let last_line = line_at + line.len() == tail.len();
        let mut skip = 0;
        for (place, ch) in line.char_indices() {
            if place < skip {
                continue;
            }
            let here = line_at + place;
            match ch {
                '`' => {
                    let width = line[place..].bytes().take_while(|b| *b == b'`').count();
                    skip = place + width;
                    match open.code {
                        Some(opened) if opened == width => open.code = None,
                        None if last_line && place + width == line.len() => open.dangling = Some(here),
                        None => open.code = Some(width),
                        _ => {}
                    }
                }
                _ if open.code.is_some() => {}
                '\\' => skip = place + 1 + line[place + 1..].chars().next().map_or(0, char::len_utf8),
                '[' => brackets.push(here),
                ']' if line[place + 1..].starts_with('(') => {
                    let opened = brackets.pop();
                    // The address ends at its closing bracket; where it does not, it is not whole yet.
                    match tail[here + 2..].find(')') {
                        Some(end) => skip = place + 2 + end + 1,
                        None if address_goes_on(&tail[here + 2..]) => {
                            open.link = opened.map(|opened| (opened, here));
                            break 'lines;
                        }
                        // Words after `](` that are no address: nothing is left out of view for them.
                        None => {}
                    }
                }
                ']' => {
                    let opened = brackets.pop();
                    if here + 1 == tail.len() && let Some(opened) = opened.filter(|&at| opens_link(tail, at) && tail.len() - at <= MOST_LINK_TEXT) {
                        open.bracket = Some(opened);
                    }
                }
                '*' | '~' | '_' => {
                    let width = line[place..].bytes().take_while(|b| *b == ch as u8).count();
                    skip = place + width;
                    let previous = tail[..here].chars().next_back();
                    let next = line[place + width..].chars().next();
                    let lone = line[..place].trim().is_empty();
                    let rule = width >= 3 && lone && line[place..].chars().all(|c| c == ch || c.is_whitespace());
                    let bullet = lone && width == 1 && ch == '*' && next.is_none_or(char::is_whitespace);
                    // An underscore is a mark only at the edge of a word (`_a_`, `__a__`): inside one it is a letter of a name (`snake_case`), and it is the same of the ones that follow it.
                    let letter = ch == '_' && previous.is_some_and(char::is_alphanumeric) && next.is_some_and(char::is_alphanumeric);
                    if rule || bullet || letter || width > 3 || (ch == '~' && width != 2) || (ch == '_' && width > 2) {
                        continue;
                    }
                    let mark = &line[place..place + width];
                    // A word that ends with an underscore that goes on into letters is not closed there (`_a_b`), as CommonMark reads it.
                    let closes = previous.is_some_and(|c| !c.is_whitespace()) && open.marks.last() == Some(&mark) && !(ch == '_' && next.is_some_and(char::is_alphanumeric));
                    if closes {
                        open.marks.pop();
                    } else if next.is_some_and(|c| !c.is_whitespace()) && may_open_after(previous) && !(ch == '_' && names_a_file(&line[place + width..])) {
                        open.marks.push(mark);
                    } else if next.is_none() && last_line && previous.is_none_or(char::is_whitespace) {
                        open.dangling = Some(here);
                    }
                }
                _ => {}
            }
        }
        at += line.len();
    }
    if open.bracket.is_none() && open.link.is_none() {
        open.bracket = brackets.iter().copied().find(|&at| opens_link(tail, at) && tail.len() - at <= MOST_LINK_TEXT);
    }
    open
}

/// `tail`, a paragraph that may be open at its end, with what is open closed; none where nothing is.
fn close_marks(tail: &str) -> Option<String> {
    let open = scan(tail);
    if open.marks.is_empty() && open.code.is_none() && open.link.is_none() && open.dangling.is_none() {
        return None;
    }
    let mut text = match open.link {
        // An address that does not end is left out with its bracket: the words of the link are shown, as words (a picture's are not).
        Some((first, _)) if first > 0 && tail.as_bytes()[first - 1] == b'!' => tail[..first - 1].to_string(),
        Some((first, here)) => format!("{}{}", &tail[..first], &tail[first + 1..here]),
        None => tail[..open.dangling.unwrap_or(tail.len())].to_string(),
    };
    // A mark that is half typed as a closer (`**bold*`) is typed out whole by the closers that follow, not twice.
    let ends = text.trim_end().len();
    let half = |mark: u8, whole: usize| {
        let run = text[..ends].bytes().rev().take_while(|b| *b == mark).count();
        (run > 0 && run < whole && text[..ends - run].chars().next_back().is_some_and(|ch| !ch.is_whitespace())).then_some(run)
    };
    let trailing = match (open.code, open.marks.last()) {
        (Some(width), _) => half(b'`', width),
        (None, Some(mark)) => half(mark.as_bytes()[0], mark.len()),
        (None, None) => None,
    };
    if let Some(run) = trailing {
        text.replace_range(ends - run..ends, "");
    }
    // The marks go before the white space at the end: a mark that closes has no space in front of it.
    let space = text.len() - text.trim_end().len();
    let rest = text.split_off(text.len() - space);
    if let Some(width) = open.code {
        text.push_str(&"`".repeat(width));
    }
    for mark in open.marks.into_iter().rev() {
        text.push_str(mark);
    }
    text.push_str(&rest);
    Some(text)
}
