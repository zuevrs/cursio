//! Words in angle brackets that are not markup (b459). The library that sets the Markdown of an answer reads `<name>` as HTML, as Markdown asks, and draws a tag
//! that has no look in the window as nothing at all: `Vec<String>` came out as `Vec`, `use <your-key> here` as `use  here`, and a line that held only `<done>` took
//! the Markdown of the lines under it away too (Markdown reads such a line as the start of a block of HTML, which runs to the next blank line). An agent writes the
//! types of its language and the places that a person fills in just so, in the middle of a sentence and with no ticks round them.
//!
//! A tag is markup where the window gives it a look or keeps the words in it as they are (`MARKUP`) and where it is a pair (`<u>` with its `</u>`, or a tag that
//! stands alone, as `<br>`): `Option<U>` is no underline that never ends. Every other tag in the text is words, and `kept` puts a backslash in front of its `<`,
//! which Markdown takes away again, so that it is shown as it was written. Nothing is put in where the text is code (a fenced block, an indented one, a span in
//! ticks), a block of HTML, a comment, an address in angle brackets (`<https://...>`, `<name@host>`: they are not tags), or the destination of a link
//! (`[a](<b c.png>)`): what is there is read as it was.

use gpui_kit::SharedString;
use std::borrow::Cow;

/// The tags that have a look in the window (the library draws them) or that hold words that it keeps as they are, so that `H<sub>2</sub>O` and `<kbd>Enter</kbd>`
/// read as they do in a browser. Compared in any case. `html`, `body`, `head`, `style` and `script` are not among them: what is in them is never drawn, and a
/// person reads the word that was written.
const MARKUP: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "blockquote", "br", "caption", "center", "cite", "code", "col", "colgroup", "dd", "del", "details", "dfn", "div", "dl", "dt", "em",
    "figcaption", "figure", "font", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "i", "img", "ins", "kbd", "li", "mark", "ol", "p", "pre", "q", "s", "samp", "small", "span",
    "strike", "strong", "sub", "summary", "sup", "table", "tbody", "td", "tfoot", "th", "thead", "tr", "tt", "u", "ul", "var", "wbr",
];

/// The tags of `MARKUP` that stand alone: no closing tag is looked for.
const ALONE: &[&str] = &["br", "col", "hr", "img", "wbr"];

/// The names that begin a block of HTML in Markdown (the sixth kind of block in the CommonMark list): a line that begins with one of them is HTML to the next
/// blank line, and what is in it is left as it was written.
const BLOCKS: &[&str] = &[
    "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center", "col", "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt",
    "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend", "li",
    "link", "main", "menu", "menuitem", "nav", "noframes", "ol", "optgroup", "option", "p", "param", "search", "section", "summary", "table", "tbody", "td", "tfoot", "th",
    "thead", "title", "tr", "track", "ul",
];

/// The longest tag that is read as one: a tag is a few names and values, and a text of thousands of `<a b="` that never close must cost a line of work each, not the
/// rest of the text.
const MOST_TAG: usize = 1024;

/// How many bytes of the lines under a run of ticks are looked at, over a whole text, for the tick that closes it: a text that is made of ticks that never close
/// costs this much and no more, and a run that is looked for after it is gone is read as the ticks that it is.
pub(super) const LOOK_AHEAD: usize = 64 * 1024;

/// How far down a paragraph a code span is looked for, for one run of ticks: a span of words that runs over more than this is not one.
const MOST_SPAN: usize = 4096;

/// How many tags that wait for their pair are held at once: a text of thousands of `<b>` is words from the thousandth, and the search for a pair stays short.
const MOST_OPEN: usize = 1024;

/// `words` as the Markdown of an answer is to be set: every tag in it that is none of `MARKUP`, and every one of them that has no pair, has a backslash put in front
/// of its `<`. What has no `<` in it, or no tag to mark, is given back as it is.
pub(super) fn kept(words: &str) -> Cow<'_, str> {
    if !words.contains('<') {
        return Cow::Borrowed(words);
    }
    let marks = marks_in(words);
    if marks.is_empty() {
        return Cow::Borrowed(words);
    }
    let mut out = String::with_capacity(words.len() + marks.len());
    let mut from = 0;
    for at in marks {
        out.push_str(&words[from..at]);
        out.push('\\');
        from = at;
    }
    out.push_str(&words[from..]);
    Cow::Owned(out)
}

/// `kept` for words that are held as a `SharedString`: the very string where nothing is marked (the library knows the same allocation again at the next frame and
/// reads it no more), and a new one where something is.
pub(super) fn shared(words: SharedString) -> SharedString {
    let marked = match kept(&words) {
        Cow::Borrowed(_) => None,
        Cow::Owned(marked) => Some(marked),
    };
    marked.map_or(words, SharedString::from)
}

/// What a block of HTML runs to: the blank line that ends a paragraph, or a marker that is in the line that ends it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Until {
    Blank,
    Marker(&'static str),
}

/// A tag that stands in the words: where its `<` is, its name as it was written, and whether it closes.
struct Tag<'a> {
    at: usize,
    name: &'a str,
    closing: bool,
}

#[cfg(test)]
thread_local! {
    /// How many of the tags that wait for their pair were looked at to find the one that a closing tag closes, for a test to count (`tests`): a closing tag
    /// that no tag of its name waits for is words with no look at all, and one that has a tag waiting is looked for among the ones that wait, and not in
    /// the text.
    static WAITING_LOOKED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The places of the `<` that are put a backslash in front of, in the order of the text.
fn marks_in(words: &str) -> Vec<usize> {
    let tags = tags_in(words);
    let mut marks = Vec::new();
    // The tags of `MARKUP` that were opened and are not closed yet, as places in `tags`.
    let mut open: Vec<usize> = Vec::new();
    // How many of them there are for each name of `MARKUP`: a closing tag of a name that none waits for is words, and the ones that wait are not read to learn it.
    let mut waiting = [0usize; MARKUP.len()];
    for (n, tag) in tags.iter().enumerate() {
        let Some(kind) = MARKUP.iter().position(|name| name.eq_ignore_ascii_case(tag.name)) else {
            marks.push(tag.at);
            continue;
        };
        if ALONE.iter().any(|name| name.eq_ignore_ascii_case(tag.name)) {
            // A tag that stands alone is the whole of itself.
        } else if !tag.closing {
            if open.len() < MOST_OPEN {
                open.push(n);
                waiting[kind] += 1;
            } else {
                marks.push(tag.at);
            }
        } else if waiting[kind] > 0
            && let Some(place) = open.iter().rposition(|&o| {
                #[cfg(test)]
                WAITING_LOOKED_AT.with(|looks| looks.set(looks.get() + 1));
                tags[o].name.eq_ignore_ascii_case(tag.name)
            })
        {
            open.remove(place);
            waiting[kind] -= 1;
        } else {
            // A tag that closes what was never opened.
            marks.push(tag.at);
        }
    }
    marks.extend(open.into_iter().map(|n| tags[n].at));
    marks.sort_unstable();
    marks
}

/// Every tag that is in the words, outside of code: where it is, what it is called and whether it closes.
fn tags_in(words: &str) -> Vec<Tag<'_>> {
    let mut tags = Vec::new();
    prose_lines(words, |from, end, span, budget| scan(words, from, end, span, budget, &mut tags));
    tags
}

/// Walks the lines of `words` that are the words of a paragraph (not a fenced block, an indented block of code, a block of HTML or a blank line) and calls `line` for
/// each with the place where its marks begin (after the quotes and the blanks that stand before them), the place where it ends, the length of the ticks of a code span
/// that is open over the end of the line before it (none when there is none, and what the line does to it is left in it) and what is left of the look ahead for the
/// tick that closes a span (`LOOK_AHEAD`). What reads the words of a paragraph (`tags_in`, `math`) walks them by this, so that they agree on what is code.
pub(super) fn prose_lines(words: &str, mut line_of: impl FnMut(usize, usize, &mut Option<usize>, &mut usize)) {
    // The mark and the length of the fence of the block of code that is open.
    let mut fence: Option<(u8, usize)> = None;
    // What the block of HTML that is open runs to.
    let mut html: Option<Until> = None;
    // The length of the ticks of a code span that was opened in an earlier line of the paragraph and is not closed yet.
    let mut span: Option<usize> = None;
    let mut blank_before = true;
    let mut in_item = false;
    let mut budget = LOOK_AHEAD;
    let mut start = 0;
    while start < words.len() {
        let end = words[start..].find('\n').map_or(words.len(), |k| start + k);
        let line = &words[start..end];
        let next = end + 1;
        let shown = without_quotes(line);
        let from = start + (line.len() - shown.len());
        let (columns, text) = indent_of(shown);
        if let Some((mark, size)) = fence {
            if (columns <= 3 || in_item) && closes_fence(text, mark, size) {
                fence = None;
            }
            blank_before = false;
            start = next;
            continue;
        }
        let blank = shown.trim().is_empty();
        if let Some(until) = html {
            let over = match until {
                Until::Blank => blank,
                Until::Marker(marker) => shown.to_ascii_lowercase().contains(marker),
            };
            if over {
                html = None;
            }
            if !(over && blank) {
                blank_before = false;
                start = next;
                continue;
            }
        }
        if blank {
            span = None;
            blank_before = true;
            start = next;
            continue;
        }
        let item = item_body(text);
        if item.is_some() {
            in_item = true;
        } else if blank_before && columns == 0 {
            in_item = false;
        }
        // A fence may interrupt a paragraph, and the fence of a list item may stand as deep as the item does (or begin on its line).
        if (columns <= 3 || in_item) && let Some(open) = opens_fence(item.unwrap_or(text)) {
            span = None;
            fence = Some(open);
            blank_before = false;
            start = next;
            continue;
        }
        if blank_before && !in_item && columns >= 4 {
            // Four spaces after a blank line and outside a list: a block of code.
            blank_before = false;
            start = next;
            continue;
        }
        if columns <= 3 && let Some(until) = starts_html_block(text) {
            span = None;
            blank_before = false;
            let ended = match until {
                Until::Blank => false,
                Until::Marker(marker) => text.get(1..).is_some_and(|rest| rest.to_ascii_lowercase().contains(marker)),
            };
            if !ended {
                html = Some(until);
            }
            start = next;
            continue;
        }
        blank_before = false;
        line_of(from, end, &mut span, &mut budget);
        start = next;
    }
}

/// A line without the `>` of the block quotes that it is in (each with the one space that may follow it).
pub(super) fn without_quotes(line: &str) -> &str {
    let mut rest = line;
    loop {
        let (columns, text) = indent_of(rest);
        match text.strip_prefix('>') {
            Some(after) if columns <= 3 => rest = after.strip_prefix(' ').unwrap_or(after),
            _ => return rest,
        }
    }
}

/// The columns that a line is set in by its spaces and tabs (a tab goes to the next multiple of four), and the line from its first mark.
pub(super) fn indent_of(line: &str) -> (usize, &str) {
    let mut columns = 0;
    for (at, byte) in line.bytes().enumerate() {
        match byte {
            b' ' => columns += 1,
            b'\t' => columns += 4 - columns % 4,
            _ => return (columns, &line[at..]),
        }
    }
    (columns, "")
}

/// What stands after the bullet or the number of a list item, if the line begins one: a bullet or a number and a stop, and then a space or the end of the line.
pub(super) fn item_body(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let marker = match bytes.first()? {
        b'-' | b'*' | b'+' => 1,
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
            if digits > 9 || !matches!(bytes.get(digits), Some(b'.' | b')')) {
                return None;
            }
            digits + 1
        }
        _ => return None,
    };
    matches!(bytes.get(marker), None | Some(b' ' | b'\t')).then(|| text[marker..].trim_start_matches([' ', '\t']))
}

/// The mark and the length of the fence that a line opens: three ticks or three tildes or more, and for ticks no tick in the words after them.
pub(super) fn opens_fence(text: &str) -> Option<(u8, usize)> {
    let mark = *text.as_bytes().first().filter(|byte| matches!(byte, b'`' | b'~'))?;
    let size = text.bytes().take_while(|byte| *byte == mark).count();
    (size >= 3 && (mark == b'~' || !text[size..].contains('`'))).then_some((mark, size))
}

/// Whether a line (from its first mark) closes the fence of `mark` and `size`: that mark at least as many times and nothing after it but blanks.
pub(super) fn closes_fence(text: &str, mark: u8, size: usize) -> bool {
    let count = text.bytes().take_while(|byte| *byte == mark).count();
    count >= size && text[count..].trim().is_empty()
}

/// What a line that begins a block of HTML runs to, or nothing where it does not begin one.
pub(super) fn starts_html_block(text: &str) -> Option<Until> {
    let rest = text.strip_prefix('<')?;
    if rest.starts_with("!--") {
        return Some(Until::Marker("-->"));
    }
    if rest.starts_with('?') {
        return Some(Until::Marker("?>"));
    }
    if rest.starts_with("![CDATA[") {
        return Some(Until::Marker("]]>"));
    }
    if rest.strip_prefix('!').is_some_and(|after| after.starts_with(|c: char| c.is_ascii_alphabetic())) {
        return Some(Until::Marker(">"));
    }
    let closing = rest.starts_with('/');
    let named = if closing { &rest[1..] } else { rest };
    let name_len = named.bytes().take_while(|byte| byte.is_ascii_alphanumeric()).count();
    let (name, after) = named.split_at(name_len);
    if !(after.is_empty() || after.starts_with([' ', '\t', '>']) || after.starts_with("/>")) {
        return None;
    }
    if !closing {
        for (raw, end) in [("script", "</script>"), ("style", "</style>"), ("pre", "</pre>"), ("textarea", "</textarea>")] {
            if name.eq_ignore_ascii_case(raw) {
                return Some(Until::Marker(end));
            }
        }
    }
    BLOCKS.iter().any(|block| block.eq_ignore_ascii_case(name)).then_some(Until::Blank)
}

/// Where a code span stands after the line `from..end`: `span` is the length of the ticks of the one that is open over the end of the line before it (none when
/// there is none) and is left as the one that is open over the end of this line. The tags that the line holds are of no interest to the one that asks (`soft_breaks`:
/// a line break inside a code span is a space of the code, and is left as it is).
pub(super) fn span_after(words: &str, from: usize, end: usize, span: &mut Option<usize>, budget: &mut usize) {
    scan(words, from, end, span, budget, &mut Vec::new());
}

/// Reads one line of words from `from` to `end` (the end of the line), taking up the tags that stand in it and passing over what is code: `span` is the length of
/// the ticks of a code span that is open from an earlier line of the paragraph, and what this line does to it.
fn scan<'a>(words: &'a str, from: usize, end: usize, span: &mut Option<usize>, budget: &mut usize, tags: &mut Vec<Tag<'a>>) {
    let bytes = words.as_bytes();
    let mut i = from;
    while i < end {
        if let Some(size) = *span {
            match find_ticks(bytes, i, end, size) {
                Some(after) => {
                    *span = None;
                    i = after;
                }
                None => return,
            }
            continue;
        }
        match bytes[i] {
            // An escaped character: not a tick that opens a span and not a `<` that opens a tag.
            b'\\' => i += 2,
            b'`' => {
                let size = ticks_at(bytes, i);
                let after = i + size;
                match find_ticks(bytes, after, end, size) {
                    Some(closed) => i = closed,
                    None if closes_later(words, end, size, budget) => {
                        *span = Some(size);
                        return;
                    }
                    None => i = after,
                }
            }
            b'<' => {
                if !is_destination(bytes, i)
                    && let Some((name, closing)) = tag_at(bytes, i)
                {
                    tags.push(Tag { at: i, name, closing });
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
}

/// How many ticks stand in a row from `at`.
pub(super) fn ticks_at(bytes: &[u8], at: usize) -> usize {
    bytes[at..].iter().take_while(|byte| **byte == b'`').count()
}

/// Where a run of exactly `size` ticks ends, if one stands in `from..end`.
pub(super) fn find_ticks(bytes: &[u8], from: usize, end: usize, size: usize) -> Option<usize> {
    let mut i = from;
    while i < end {
        if bytes[i] == b'`' {
            let run = ticks_at(bytes, i);
            if run == size {
                return Some(i + run);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

/// Whether a run of `size` ticks that is not closed in its own line is closed in the lines of the paragraph that follow (`end` is the end of its line). The
/// lines are looked at only to a blank line, to the start of a fence, to `MOST_SPAN` bytes and while `budget` lasts.
pub(super) fn closes_later(words: &str, end: usize, size: usize, budget: &mut usize) -> bool {
    let bytes = words.as_bytes();
    let limit = (end + 1 + MOST_SPAN).min(words.len());
    let mut at = end + 1;
    while at < limit && *budget > 0 {
        let stop = words[at..].find('\n').map_or(words.len(), |k| at + k);
        let line = &words[at..stop];
        *budget = budget.saturating_sub(line.len() + 1);
        if line.trim().is_empty() || opens_fence(indent_of(line).1).is_some() {
            return false;
        }
        if find_ticks(bytes, at, stop, size).is_some() {
            return true;
        }
        at = stop + 1;
    }
    false
}

/// Whether the `<` at `at` begins the address of a link: `[text](<an address with blanks>)`.
fn is_destination(bytes: &[u8], at: usize) -> bool {
    at >= 2 && bytes[at - 1] == b'(' && bytes[at - 2] == b']'
}

/// The name of the tag that begins at `at` (a `<`) and whether it closes, if what is there is a tag as Markdown reads one: an opening tag with the attributes that
/// it may have, or a closing one, and nothing else (`<https://...>`, `<name@host>`, `<!-- -->`, `<'a>`, `a<b` and `x < y` are not tags).
pub(super) fn tag_at(bytes: &[u8], at: usize) -> Option<(&str, bool)> {
    let bytes = &bytes[at..bytes.len().min(at + MOST_TAG)];
    let closing = bytes.get(1) == Some(&b'/');
    let begin = if closing { 2 } else { 1 };
    if !bytes.get(begin)?.is_ascii_alphabetic() {
        return None;
    }
    let mut i = begin;
    while bytes.get(i).is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'-') {
        i += 1;
    }
    let name = std::str::from_utf8(&bytes[begin..i]).ok()?;
    if closing {
        i = skip_blanks(bytes, i)?;
        return (bytes.get(i) == Some(&b'>')).then_some((name, true));
    }
    loop {
        let before = i;
        i = skip_blanks(bytes, i)?;
        match bytes.get(i)? {
            b'>' => return Some((name, false)),
            b'/' => return (bytes.get(i + 1) == Some(&b'>')).then_some((name, false)),
            byte if i > before && (byte.is_ascii_alphabetic() || matches!(byte, b'_' | b':')) => {
                while bytes.get(i).is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b':' | b'-')) {
                    i += 1;
                }
                let named = i;
                i = skip_blanks(bytes, i)?;
                if bytes.get(i) == Some(&b'=') {
                    i = skip_blanks(bytes, i + 1)?;
                    i = value_at(bytes, i)?;
                } else {
                    i = named;
                }
            }
            _ => return None,
        }
    }
}

/// Past the spaces, tabs and line ends from `i`; none where a blank line is crossed (the paragraph is over there, so no tag runs on).
fn skip_blanks(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut lines = 0;
    while let Some(byte) = bytes.get(i) {
        match byte {
            b' ' | b'\t' | b'\r' => {}
            b'\n' => {
                lines += 1;
                if lines > 1 {
                    return None;
                }
            }
            _ => break,
        }
        i += 1;
    }
    Some(i)
}

/// Past the value of an attribute from `i`: between quotes, or a run of the bytes that Markdown allows in one that is not.
fn value_at(bytes: &[u8], i: usize) -> Option<usize> {
    match *bytes.get(i)? {
        quote @ (b'"' | b'\'') => bytes[i + 1..].iter().position(|byte| *byte == quote).map(|close| i + 1 + close + 1),
        _ => {
            let run = bytes[i..].iter().take_while(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b'=' | b'<' | b'>' | b'`')).count();
            (run > 0).then_some(i + run)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mutate::{LIMIT, thread_cpu_time};

    fn marked(words: &str) -> String {
        kept(words).into_owned()
    }

    #[test]
    fn words_with_no_angle_bracket_and_words_with_no_tag_to_mark_are_given_back_as_they_are() {
        assert!(matches!(kept("plain words, a `code span` and a [link](https://example.com)"), Cow::Borrowed(_)));
        assert!(matches!(kept("<b>bold</b> and <https://example.com/a?b=1>"), Cow::Borrowed(_)));
        assert!(matches!(kept(""), Cow::Borrowed(_)));
    }

    #[test]
    fn a_type_and_a_place_to_fill_in_are_marked_so_that_the_words_stay() {
        assert_eq!(marked("use <your-key> here and Vec<String>"), "use \\<your-key> here and Vec\\<String>");
        assert_eq!(marked("a </String> that closes"), "a \\</String> that closes");
        assert_eq!(marked("Box<dyn Error> and Foo<T> and <Foo bar=\"x\"> and <Foo />"), "Box\\<dyn Error> and Foo\\<T> and \\<Foo bar=\"x\"> and \\<Foo />");
        assert_eq!(marked("HashMap<String, Vec<u8>>"), "HashMap<String, Vec\\<u8>>");
        assert_eq!(marked("<done>\nafter"), "\\<done>\nafter");
    }

    #[test]
    fn the_tags_that_have_a_look_in_the_window_stay_markup_in_any_case_where_they_are_a_pair() {
        for words in [
            "a <b>bold</b> and <i>slanted</i> and <br> and <br/> and <br />",
            "H<sub>2</sub>O and x<sup>2</sup> and <kbd>Enter</kbd> and <span style=\"color: red\">red</span>",
            "a <a href=\"https://example.com\" title='t'>link</a> and <img src=\"a.png\" alt=x> and <BR> and <Strong>x</Strong>",
            "a <details><summary>more</summary>text</details> and <del>gone</del> and <mark>marked</mark>",
            "an <u>underline</u> and <B>bold</b> and <b><i>both</b></i>",
        ] {
            assert_eq!(marked(words), words);
        }
    }

    #[test]
    fn a_tag_of_html_that_is_a_letter_of_a_type_is_words_where_nothing_closes_it() {
        assert_eq!(marked("Option<U> and Foo<A> and Map<K, V> and Box<B>"), "Option\\<U> and Foo\\<A> and Map<K, V> and Box\\<B>");
        assert_eq!(marked("a </b> that was never opened and <i>never closed"), "a \\</b> that was never opened and \\<i>never closed");
        assert_eq!(marked("<b>one</b> and <b>two"), "<b>one</b> and \\<b>two");
    }

    #[test]
    fn what_is_not_a_tag_as_markdown_reads_one_is_left_as_it_is() {
        for words in [
            "a < b and x<y and 1<2 and <3 and a <= b and <> and < b>",
            "an address <https://example.com/a?b=1> and <mailto:a@b.co> and <a@b.co>",
            "a comment <!-- note --> and <?php ?> and <![CDATA[x]]> and <!DOCTYPE html>",
            "a lifetime <'a> and a reference Option<&str> and a path <./x> and if a<b && c>d",
            "a tag with no end <foo bar=\"x and <foo bar=x",
            "math $x<y$ and an entity &lt;Foo&gt;",
        ] {
            assert_eq!(marked(words), words);
        }
    }

    #[test]
    fn a_tag_over_two_lines_is_marked_at_its_start_and_one_over_a_blank_line_is_not_a_tag() {
        assert_eq!(marked("see <foo\nbar=\"x\"> here"), "see \\<foo\nbar=\"x\"> here");
        assert_eq!(marked("see <foo\n\nbar=\"x\"> here"), "see <foo\n\nbar=\"x\"> here");
    }

    #[test]
    fn code_in_ticks_is_left_as_it_is_and_the_words_round_it_are_marked() {
        assert_eq!(marked("`Vec<String>` and Vec<String>"), "`Vec<String>` and Vec\\<String>");
        assert_eq!(marked("``a ` b <T>`` and <T>"), "``a ` b <T>`` and \\<T>");
        // A tick that is never closed is a tick, and the tag after it is words.
        assert_eq!(marked("a ` b <T>"), "a ` b \\<T>");
        assert_eq!(marked("a ```` b ``` <T>"), "a ```` b ``` \\<T>");
        // A tick that is escaped does not open a span.
        assert_eq!(marked("a \\`b <T> c`"), "a \\`b \\<T> c`");
        // A span that runs over two lines of a paragraph is one, and one that a blank line cuts is not.
        assert_eq!(marked("a `b <T>\nc <U>` d <V>"), "a `b <T>\nc <U>` d \\<V>");
        assert_eq!(marked("a `b <T>\n\nc <U>` d"), "a `b \\<T>\n\nc \\<U>` d");
    }

    #[test]
    fn fenced_code_is_left_whole_and_the_words_after_it_are_marked() {
        assert_eq!(marked("```rust\nlet v: Vec<String>;\n```\nthen Vec<u8>"), "```rust\nlet v: Vec<String>;\n```\nthen Vec\\<u8>");
        assert_eq!(marked("~~~\n<T>\n~~~\n<X>"), "~~~\n<T>\n~~~\n\\<X>");
        assert_eq!(marked("````\n```\n<T>\n```\n````\n<X>"), "````\n```\n<T>\n```\n````\n\\<X>");
        // A fence that is not closed runs to the end.
        assert_eq!(marked("before <X>\n```\n<T>\n<Y>"), "before \\<X>\n```\n<T>\n<Y>");
        // A fence in a block quote, in an item of a list as deep as the item is, and one that begins on the line of the item.
        assert_eq!(marked("> ```\n> Vec<T>\n> ```\n> Vec<X>"), "> ```\n> Vec<T>\n> ```\n> Vec\\<X>");
        assert_eq!(marked("- item\n\n    ```\n    Vec<T>\n    ```\n  then Vec<X>"), "- item\n\n    ```\n    Vec<T>\n    ```\n  then Vec\\<X>");
        assert_eq!(marked("- ```\n  Vec<T>\n\n  Vec<Y>\n  ```\n- Vec<X>"), "- ```\n  Vec<T>\n\n  Vec<Y>\n  ```\n- Vec\\<X>");
    }

    #[test]
    fn indented_code_is_left_where_it_is_code_and_the_lines_that_go_on_a_paragraph_or_an_item_are_not() {
        assert_eq!(marked("text\n\n    Vec<String>\n\nthen Vec<X>"), "text\n\n    Vec<String>\n\nthen Vec\\<X>");
        assert_eq!(marked("text\n    Vec<String>"), "text\n    Vec\\<String>");
        assert_eq!(marked("- item\n\n    Vec<String>"), "- item\n\n    Vec\\<String>");
        assert_eq!(marked("1. item\n\n\tVec<String>"), "1. item\n\n\tVec\\<String>");
        assert_eq!(marked("\tVec<String>"), "\tVec<String>");
    }

    #[test]
    fn a_block_of_html_is_left_whole_and_the_words_after_it_are_marked() {
        assert_eq!(marked("<div>\nVec<String>\n</div>\n\nafter Vec<String>"), "<div>\nVec<String>\n</div>\n\nafter Vec\\<String>");
        assert_eq!(marked("<!-- Vec<T>\nmore <X> -->\nthen <Y>"), "<!-- Vec<T>\nmore <X> -->\nthen \\<Y>");
        // The whole line of a comment is HTML, as Markdown reads it.
        assert_eq!(marked("<!-- one --> and <Y>"), "<!-- one --> and <Y>");
        assert_eq!(marked("<pre>\nVec<T>\n\nmore <X>\n</pre>\nthen <Y>"), "<pre>\nVec<T>\n\nmore <X>\n</pre>\nthen \\<Y>");
        assert_eq!(marked("<details>\n<summary>Vec<T></summary>\n\ninside\n</details>"), "<details>\n<summary>Vec<T></summary>\n\ninside\n</details>");
    }

    #[test]
    fn the_address_of_a_link_in_angle_brackets_is_left_and_the_words_of_a_link_are_marked() {
        assert_eq!(marked("a [file](<my file.png>) and ![shot](<a b.png>)"), "a [file](<my file.png>) and ![shot](<a b.png>)");
        assert_eq!(marked("[Vec<String>](https://example.com)"), "[Vec\\<String>](https://example.com)");
        assert_eq!(marked("| a | Vec<String> |\n|---|---|\n| <x-y> | `Vec<u8>` |"), "| a | Vec\\<String> |\n|---|---|\n| \\<x-y> | `Vec<u8>` |");
        assert_eq!(marked("## The <Name> of it"), "## The \\<Name> of it");
    }

    #[test]
    fn a_bracket_that_is_marked_already_is_not_marked_again_and_marking_twice_is_marking_once() {
        assert_eq!(marked("an \\<escaped> one and <plain>"), "an \\<escaped> one and \\<plain>");
        let once = marked("use <your-key> in Vec<String>\n```\n<T>\n```\n<done>\nafter");
        assert_eq!(marked(&once), once);
    }

    #[test]
    fn a_text_that_a_stranger_wrote_to_be_slow_is_read_in_bounded_time() {
        let texts = [
            "<a b=\"".repeat(20_000),
            "<a".repeat(40_000),
            "<".repeat(60_000),
            "`<a>".repeat(20_000),
            "`\n".repeat(20_000),
            "``` `` ` \n".repeat(8_000),
            "<a b='x'\n".repeat(20_000),
            format!("{}\n{}", "`".repeat(30_000), "<a>".repeat(10_000)),
            (1..300).map(|n| format!("{} <T>\n", "`".repeat(n))).collect::<String>(),
            "<b>".repeat(30_000),
            format!("{}{}{}", "<b>".repeat(15_000), "<i>".repeat(15_000), "</b>".repeat(15_000)),
        ];
        for (n, text) in texts.iter().enumerate() {
            let began = thread_cpu_time();
            let made = kept(text);
            let took = thread_cpu_time() - began;
            assert!(made.len() >= text.len(), "text {n} lost bytes");
            assert!(took < LIMIT, "text {n} took {took:?} of thread CPU time");
        }
    }

    /// The marks of `words` by the plain definition of a pair: a closing tag of `MARKUP` is paired with the last tag of its name that waits, which is looked for among all
    /// that wait.
    fn plain_marks(words: &str) -> Vec<usize> {
        let tags = tags_in(words);
        let mut marks = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        for (n, tag) in tags.iter().enumerate() {
            let known = MARKUP.iter().any(|name| name.eq_ignore_ascii_case(tag.name));
            if !known {
                marks.push(tag.at);
            } else if ALONE.iter().any(|name| name.eq_ignore_ascii_case(tag.name)) {
                // A tag that stands alone is the whole of itself.
            } else if !tag.closing {
                if open.len() < MOST_OPEN {
                    open.push(n);
                } else {
                    marks.push(tag.at);
                }
            } else if let Some(place) = open.iter().rposition(|&o| tags[o].name.eq_ignore_ascii_case(tag.name)) {
                open.remove(place);
            } else {
                marks.push(tag.at);
            }
        }
        marks.extend(open.into_iter().map(|n| tags[n].at));
        marks.sort_unstable();
        marks
    }

    #[test]
    fn the_marks_of_a_text_are_the_ones_the_plain_definition_of_a_pair_gives() {
        let pieces = ["<b>", "</b>", "<i>", "</i>", "<p>", "</p>", "<br>", "<T>", "</T>", "<a href=\"x\">", "</a>", " word ", "Vec<u8>", "`<b>`", "\n", "<B>", "</I>", "<kbd>", "</KBD>"];
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for soup in 0..400 {
            let count = 1 + (next() % 60) as usize;
            let text: String = (0..count).map(|_| pieces[(next() % pieces.len() as u64) as usize]).collect();
            assert_eq!(marks_in(&text), plain_marks(&text), "soup {soup}: {text:?}");
        }
        // The tags that wait are more than the room for them, and the ones that close are of the names that wait and of names that do not.
        let over = MOST_OPEN + 76;
        for text in [
            format!("{}{}", "<b>".repeat(over), "</b>".repeat(over)),
            format!("{}{}", "<b>".repeat(MOST_OPEN), "</i></b></p>".repeat(over)),
            format!("{}{}{}", "<b>".repeat(500), "<i>".repeat(over), "</b></i>".repeat(over)),
            format!("{}{}", "<i><b>".repeat(over), "</I></B>".repeat(over)),
        ] {
            assert_eq!(marks_in(&text), plain_marks(&text), "{} bytes of tags", text.len());
        }
    }

    #[test]
    fn a_closing_tag_that_no_tag_waits_for_is_marked_with_no_look_at_the_tags_that_wait() {
        // As many tags wait for their pair as there is room for (`MOST_OPEN`), and every closing tag after them is of another name: each is words, and the tags that wait
        // are not read again for each of them.
        let closers = 5_000;
        let text = format!("{}{}", "<b>".repeat(MOST_OPEN), "</i>".repeat(closers));
        WAITING_LOOKED_AT.with(|looks| looks.set(0));
        let marks = marks_in(&text);
        let looked = WAITING_LOOKED_AT.with(|looks| looks.get());
        assert_eq!(marks.len(), MOST_OPEN + closers, "every tag of it is words");
        assert!(looked <= closers, "{looked} looks at the tags that wait, for {closers} closing tags that no tag waits for");
        // The tags that do wait are found where they stand: the last of them is the first one looked at.
        let text = format!("{}{}", "<b>".repeat(MOST_OPEN), "</b>".repeat(MOST_OPEN));
        WAITING_LOOKED_AT.with(|looks| looks.set(0));
        assert!(marks_in(&text).is_empty(), "a pair is no words");
        let looked = WAITING_LOOKED_AT.with(|looks| looks.get());
        assert!(looked <= 2 * MOST_OPEN, "{looked} looks to close {MOST_OPEN} tags that each close the last that waits");
    }
}
