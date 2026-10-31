//! A single line break inside an answer is a line break (`t1` of `build97_p3_threads_browser_computers`; his answer A to question Q9 of 2026-10-30: "keep it as a line break,
//! as Tern and most chat windows do"). What a person types into the field is plain text and always kept its lines (`user_row`), while Markdown reads a bare line ending in
//! the middle of a paragraph as a space and the library that sets the answers does the same (its `markdown.rs` collapses it where it reads a run of text, and has no option
//! to keep it), so two lines that an agent wrote one under the other were drawn as one line.
//!
//! `keep_soft_breaks` puts the two spaces that Markdown itself reads as a hard break at the end of each line that a line of the same paragraph follows, so that the library
//! draws the break and reads every other mark of the words as it was. Only the words that are handed to the library are changed: what Copy puts on the clipboard and what is
//! kept of the answer are the words as the agent wrote them. Nothing is put in where the line is not a line of a paragraph: a fence, a heading, a rule, a block of HTML, a
//! table, a link definition, a line of indented code, the marker of an item or a quotation (a line of an item or a quotation that goes on is a line of a paragraph, and a
//! line that begins one is not), a line that is the underline of a heading (the lines above it are the one line of the heading), a line that already ends in a break (two
//! spaces, a backslash, `<br>`), and a line that ends inside a span of code (the break is a blank of the code).
//!
//! An answer that is still being written is set by the same rule at every step: a break is put in where a line has followed it, so what was drawn does not change when the
//! next line comes (the last line of the words has no break after it, and the end of a line that has none yet is no place for one).

use super::angles::{self, Until};
use gpui_kit::SharedString;
use std::borrow::Cow;

/// What a hard break is written as at the end of a line.
const HARD: &str = "  ";

/// `words` as the Markdown of an answer is to be set: two spaces at the end of every line that a line of the same paragraph follows and that has no break of its own. What
/// has no line end in it, or none to put them at, is given back as it is.
pub(super) fn keep_soft_breaks(words: &str) -> Cow<'_, str> {
    if !words.contains('\n') {
        return Cow::Borrowed(words);
    }
    let marks = marks_in(words);
    if marks.is_empty() {
        return Cow::Borrowed(words);
    }
    let mut out = String::with_capacity(words.len() + HARD.len() * marks.len());
    let mut from = 0;
    for at in marks {
        out.push_str(&words[from..at]);
        out.push_str(HARD);
        from = at;
    }
    out.push_str(&words[from..]);
    Cow::Owned(out)
}

/// `keep_soft_breaks` for words that are held as a `SharedString`: the very string where nothing is put in (the library knows the same allocation again at the next frame and
/// reads it no more), and a new one where something is.
pub(super) fn shared(words: SharedString) -> SharedString {
    let kept = match keep_soft_breaks(&words) {
        Cow::Borrowed(_) => None,
        Cow::Owned(kept) => Some(kept),
    };
    kept.map_or(words, SharedString::from)
}

/// Where the breaks of the paragraph that is open stand, and what is known of it.
#[derive(Default)]
struct Walk {
    /// The places of the two spaces that are settled: the paragraphs that are over.
    marks: Vec<usize>,
    /// The places of the paragraph that is open: they are settled when it ends as a paragraph, and dropped when a line of `===` or `---` under it makes it a heading.
    pending: Vec<usize>,
    /// Whether a line of plain words is open, which the next line of plain words goes on.
    open: bool,
    /// The end of the last line of the open paragraph if a break after it is one to put two spaces at: none where the line already ends in a break or inside a code span.
    at: Option<usize>,
}

impl Walk {
    /// What was open is over, and it was a paragraph (or was not one): its breaks are settled.
    fn close(&mut self) {
        self.marks.append(&mut self.pending);
        self.open = false;
        self.at = None;
    }

    /// What was open is over, and it was a heading, which is one line to the eye: its breaks stay as they were.
    fn heading(&mut self) {
        self.pending.clear();
        self.open = false;
        self.at = None;
    }

    /// A line of plain words that ends at `end`; `goes_on` is false where a break after it is not one to put two spaces at.
    fn text(&mut self, end: usize, goes_on: bool) {
        if self.open && let Some(at) = self.at {
            self.pending.push(at);
        }
        self.open = true;
        self.at = goes_on.then_some(end);
    }
}

/// The places, in the order of the text, where two spaces are put: the end of the words of a line (before its carriage return) that a line of the same paragraph follows.
fn marks_in(words: &str) -> Vec<usize> {
    let bytes = words.as_bytes();
    let mut walk = Walk::default();
    // The mark and the length of the fence of the block of code that is open, and what the block of HTML that is open runs to (as `angles` reads them).
    let mut fence: Option<(u8, usize)> = None;
    let mut html: Option<Until> = None;
    // The length of the ticks of a code span that is open over the end of the last line, and how much of the lines after a run of ticks is looked at for the tick that closes it.
    let mut span: Option<usize> = None;
    let mut budget = angles::LOOK_AHEAD;
    // Whether the lines are the rows of a table (its head is known by the row under it), whether they are in an item of a list, whether the line before was blank, and how far in
    // the quotation marks of the last line reached.
    let mut table = false;
    let mut in_item = false;
    let mut blank_before = true;
    let mut quote = 0;
    // The column where the words of the last item begin: a line of dashes or of `=` under the paragraph of an item is its underline only from there on, and a line of
    // dashes that stands further out is the marker of the next item (an empty one) or a line of the words that goes on, and not a heading.
    let mut item_col = 0;
    let mut start = 0;
    while start < words.len() {
        let stop = words[start..].find('\n').map_or(words.len(), |k| start + k);
        let next = stop + 1;
        let end = if stop < words.len() && stop > start && bytes[stop - 1] == b'\r' { stop - 1 } else { stop };
        let line = &words[start..end];
        let shown = angles::without_quotes(line);
        let from = start + (line.len() - shown.len());
        let (columns, text) = angles::indent_of(shown);
        let blank = shown.trim().is_empty();
        // A line with a different quotation in front of it is not the next line of the paragraph above it.
        let marked = line.len() - shown.len();
        if marked != quote {
            walk.close();
            quote = marked;
        }
        if let Some((mark, size)) = fence {
            if (columns <= 3 || in_item) && angles::closes_fence(text, mark, size) {
                fence = None;
            }
            blank_before = false;
            start = next;
            continue;
        }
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
            walk.close();
            span = None;
            table = false;
            blank_before = true;
            start = next;
            continue;
        }
        let item = angles::item_body(text);
        // Where a line of `=` or of dashes must stand to be the underline of the paragraph above it (if one is open): in the item that the paragraph is in, or within three columns of the edge.
        let under = if in_item { columns >= item_col && columns < item_col + 4 } else { columns <= 3 };
        if item.is_some() {
            in_item = true;
        } else if blank_before && columns == 0 {
            in_item = false;
        }
        // A line that begins a block of its own: what is open is over, and a span of code that was open is a tick (a block is read before the words in it).
        let block = if (columns <= 3 || in_item) && let Some(open) = angles::opens_fence(item.unwrap_or(text)) {
            fence = Some(open);
            true
        } else if !walk.open && !table && columns >= if in_item { item_col + 4 } else { 4 } {
            // Four spaces more than the edge of the words of the item (or than the edge) where no paragraph is open: a block of code.
            true
        } else if columns <= 3 && let Some(until) = angles::starts_html_block(text) {
            let ended = match until {
                Until::Blank => false,
                Until::Marker(marker) => text.get(1..).is_some_and(|rest| rest.to_ascii_lowercase().contains(marker)),
            };
            if !ended {
                html = Some(until);
            }
            true
        } else {
            columns <= 3 && (is_heading(text) || is_rule(text))
        };
        if block {
            // A line of dashes under words is the underline of a heading, which the test above takes for a rule: the words above it are the heading.
            if walk.open && under && is_underline(text) {
                walk.heading();
            } else {
                walk.close();
            }
            span = None;
            table = false;
            blank_before = false;
            start = next;
            continue;
        }
        if walk.open && under && is_underline(text) {
            walk.heading();
            span = None;
            blank_before = false;
            start = next;
            continue;
        }
        // The head of a table is the line over a row of cells of dashes, and the rows go on to a blank line or to a block of another kind.
        let head = !table && text.contains('|') && next_row_is_delimiter(words, next);
        if head || (table && item.is_none()) {
            walk.close();
            span = None;
            table = true;
            blank_before = false;
            start = next;
            continue;
        }
        table = false;
        if let Some(body) = item {
            // The marker begins a block, and the words after it are the first line of the paragraph of the item when they are plain words.
            item_col = content_column(columns, text, body);
            walk.close();
            span = None;
            blank_before = false;
            // Five blanks or more after the marker make the first block of the item one of code, whatever the words are.
            if is_plain(body) && blanks_after_marker(text, body) <= 4 {
                angles::span_after(words, from, end, &mut span, &mut budget);
                walk.text(end, span.is_none() && !ends_hard(line));
            }
            start = next;
            continue;
        }
        if !walk.open && is_definition(text) {
            blank_before = false;
            start = next;
            continue;
        }
        blank_before = false;
        angles::span_after(words, from, end, &mut span, &mut budget);
        walk.text(end, span.is_none() && !ends_hard(line));
        start = next;
    }
    walk.close();
    walk.marks
}

/// The blanks between the marker of the item that `text` begins and its `body`.
fn blanks_after_marker(text: &str, body: &str) -> usize {
    let marker = text.bytes().position(|byte| byte == b' ' || byte == b'\t').unwrap_or(text.len());
    text.len() - marker - body.len()
}

/// The column where the words of the item that `text` begins stand: after its marker and the blanks that follow it (one blank when nothing follows the marker, and when five or more do).
fn content_column(columns: usize, text: &str, body: &str) -> usize {
    let marker = text.bytes().position(|byte| byte == b' ' || byte == b'\t').unwrap_or(text.len());
    let blanks = blanks_after_marker(text, body);
    columns + marker + if body.is_empty() || blanks > 4 { 1 } else { blanks }
}

/// Whether the line after the one that ends at `next` (where it begins) is the row of dashes under the head of a table.
fn next_row_is_delimiter(words: &str, next: usize) -> bool {
    let Some(rest) = words.get(next..).filter(|rest| !rest.is_empty()) else { return false };
    let line = rest.split('\n').next().unwrap_or_default().trim_end_matches('\r');
    let (columns, text) = angles::indent_of(angles::without_quotes(line));
    columns <= 3 && is_delimiter_row(text)
}

/// A heading of the kind that is written on one line: one to six `#` and then a blank or the end of the line.
fn is_heading(text: &str) -> bool {
    let hashes = text.bytes().take_while(|byte| *byte == b'#').count();
    (1..=6).contains(&hashes) && matches!(text.as_bytes().get(hashes), None | Some(b' ' | b'\t'))
}

/// A thematic break: three or more of one of `-`, `*` and `_`, and nothing else but blanks.
fn is_rule(text: &str) -> bool {
    let Some(mark) = text.bytes().next().filter(|byte| matches!(byte, b'-' | b'*' | b'_')) else { return false };
    let mut count = 0;
    for byte in text.bytes() {
        if byte == mark {
            count += 1;
        } else if !matches!(byte, b' ' | b'\t') {
            return false;
        }
    }
    count >= 3
}

/// The line that makes the words above it a heading: any number of `=`, or of `-`, and then blanks.
fn is_underline(text: &str) -> bool {
    let text = text.trim_end_matches([' ', '\t']);
    !text.is_empty() && (text.bytes().all(|byte| byte == b'=') || text.bytes().all(|byte| byte == b'-'))
}

/// The row under the head of a table: cells of dashes (with a colon for the side they lean to) between pipes.
fn is_delimiter_row(text: &str) -> bool {
    let text = text.trim();
    text.contains('|') && text.contains('-') && text.bytes().all(|byte| matches!(byte, b'|' | b':' | b'-' | b' ' | b'\t'))
}

/// A link definition (or a note's): a label in square brackets, a colon, and what it stands for.
fn is_definition(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('[') else { return false };
    rest.find("]:").is_some_and(|at| at > 0 && !rest[..at].contains(['[', ']']))
}

/// Whether the words after the marker of an item are plain words, and not another block that an item holds (a heading, a quotation, a fence, a table, an item, a rule).
fn is_plain(body: &str) -> bool {
    let body = body.trim();
    !body.is_empty()
        && !body.starts_with(['#', '>', '|', '<'])
        && angles::opens_fence(body).is_none()
        && angles::item_body(body).is_none()
        && !is_rule(body)
        && !is_definition(body)
}

/// Whether the line already ends in a break: two spaces, a backslash, or a `<br>`.
fn ends_hard(line: &str) -> bool {
    let bytes = line.as_bytes();
    if bytes.ends_with(b"  ") || bytes.last() == Some(&b'\\') {
        return true;
    }
    let trimmed = bytes.trim_ascii_end();
    [&b"<br>"[..], b"<br/>", b"<br />"].iter().any(|tag| trimmed.len() >= tag.len() && trimmed[trimmed.len() - tag.len()..].eq_ignore_ascii_case(tag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mutate::{LIMIT, thread_cpu_time};

    fn kept(words: &str) -> String {
        keep_soft_breaks(words).into_owned()
    }

    /// The words must come back as they are: nothing is put in, and the very string is given back (no copy).
    fn stays(words: &str) {
        match keep_soft_breaks(words) {
            Cow::Borrowed(same) => assert_eq!(same, words),
            Cow::Owned(changed) => panic!("{words:?} was changed to {changed:?}"),
        }
    }

    #[test]
    fn two_lines_of_a_paragraph_are_two_lines() {
        assert_eq!(kept("one\ntwo"), "one  \ntwo");
        assert_eq!(kept("one\ntwo\nthree"), "one  \ntwo  \nthree");
        assert_eq!(kept("a\nb\n\nc\nd"), "a  \nb\n\nc  \nd");
        assert_eq!(kept("one\n\n\ntwo\nthree"), "one\n\n\ntwo  \nthree");
    }

    #[test]
    fn words_with_no_line_end_and_one_line_with_its_end_are_given_back_as_they_are() {
        stays("");
        stays("one line only");
        stays("one line only\n");
        stays("one\n\ntwo");
        stays("\n\none\n\n");
    }

    #[test]
    fn the_last_line_has_no_break_after_it_and_a_line_end_after_it_is_left_as_it_is() {
        assert_eq!(kept("one\ntwo\n"), "one  \ntwo\n");
        assert_eq!(kept("one\r\ntwo\r\n"), "one  \r\ntwo\r\n");
    }

    #[test]
    fn a_line_that_ends_in_a_break_already_is_left_and_the_lines_after_it_are_still_one_paragraph() {
        stays("one  \ntwo");
        stays("one   \ntwo");
        stays("one\\\ntwo");
        stays("one<br>\ntwo");
        stays("one<br/>\ntwo");
        stays("one <BR />\ntwo");
        assert_eq!(kept("one  \ntwo\nthree"), "one  \ntwo  \nthree");
        // One blank at the end is no break, and a tab neither.
        assert_eq!(kept("one \ntwo"), "one   \ntwo");
        assert_eq!(kept("one\t\ntwo"), "one\t  \ntwo");
    }

    #[test]
    fn a_text_with_carriage_returns_has_its_two_spaces_before_them() {
        assert_eq!(kept("one\r\ntwo\r\nthree"), "one  \r\ntwo  \r\nthree");
        assert_eq!(kept("one\r\n\r\ntwo\r\nthree"), "one\r\n\r\ntwo  \r\nthree");
        stays("one  \r\ntwo");
    }

    #[test]
    fn fenced_code_is_left_whole() {
        stays("```\na\nb\n```");
        assert_eq!(kept("```rust\nlet a = 1;\nlet b = 2;\n```\nc\nd"), "```rust\nlet a = 1;\nlet b = 2;\n```\nc  \nd");
        assert_eq!(kept("a\nb\n```\nc\nd\n```"), "a  \nb\n```\nc\nd\n```");
        assert_eq!(kept("~~~\n```\nx\ny\n```\n~~~\nthen\nmore"), "~~~\n```\nx\ny\n```\n~~~\nthen  \nmore");
        // A fence that is not closed runs to the end, and a fence in an item and one in a quotation are code as well.
        stays("text\n```\nc\nd");
        stays("- item\n\n    ```\n    c\n    d\n    ```");
        stays("> ```\n> c\n> d\n> ```");
    }

    #[test]
    fn a_heading_a_rule_and_the_line_after_them_are_not_joined_in_a_paragraph() {
        stays("# Title\ntext");
        stays("text\n# Heading\nmore");
        stays("###### Six\nmore");
        assert_eq!(kept("a\nb\n# Heading\nc\nd"), "a  \nb\n# Heading\nc  \nd");
        stays("a\n***\nb");
        stays("a\n___\nb");
        stays("a\n- - -\nb");
        // `#hashtag` and seven hashes are words.
        assert_eq!(kept("#hashtag\nmore"), "#hashtag  \nmore");
        assert_eq!(kept("####### seven\nmore"), "####### seven  \nmore");
    }

    #[test]
    fn the_lines_over_an_underline_are_a_heading_and_stay_one_line_of_it() {
        stays("Title\n=====");
        stays("Title\n-----");
        stays("Line one\nline two\n===");
        stays("Line one\nline two\n---");
        stays("Line one\nline two\n-");
        assert_eq!(kept("para a\npara b\n\nTitle\n===\nafter\nmore"), "para a  \npara b\n\nTitle\n===\nafter  \nmore");
    }

    #[test]
    fn the_items_of_a_list_are_left_and_the_line_of_an_item_that_goes_on_is_a_line_of_its_paragraph() {
        stays("- a\n- b\n- c");
        stays("1. a\n2. b");
        stays("1) a\n2) b");
        stays("* a\n+ b");
        assert_eq!(kept("- a\n  b"), "- a  \n  b");
        assert_eq!(kept("- a\n  b\n- c\n  d\n  e"), "- a  \n  b\n- c  \n  d  \n  e");
        assert_eq!(kept("1. one\n   two"), "1. one  \n   two");
        assert_eq!(kept("a\nb\n- item\n  more"), "a  \nb\n- item  \n  more");
        // What an item holds that is no plain words has no paragraph to go on.
        stays("- # head\n  more");
        stays("- > quote\n  more");
        stays("- ---\n  more");
        stays("-\n  more");
    }

    #[test]
    fn the_lines_of_a_quotation_are_a_paragraph_and_a_line_that_leaves_one_or_enters_one_is_not_joined_to_it() {
        assert_eq!(kept("> a\n> b"), "> a  \n> b");
        assert_eq!(kept("> a\n> b\n> c"), "> a  \n> b  \n> c");
        assert_eq!(kept(">a\n>b"), ">a  \n>b");
        stays("> a\nb");
        stays("a\n> b");
        stays("> a\n\n> b");
        assert_eq!(kept("> > a\n> > b"), "> > a  \n> > b");
        stays("> a\n> > b");
    }

    #[test]
    fn a_table_is_left_whole_and_the_paragraph_over_it_is_not_joined_to_its_head() {
        stays("| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |");
        stays("a | b\n--|--\n1 | 2\n3 | 4");
        stays("| a |\n| - |\n| 1 |\nrow with no pipe\nanother");
        assert_eq!(kept("x\ny\n| a | b |\n|---|---|\n| 1 | 2 |"), "x  \ny\n| a | b |\n|---|---|\n| 1 | 2 |");
        assert_eq!(kept("| a | b |\n|:--|--:|\n| 1 | 2 |\n\nafter\nmore"), "| a | b |\n|:--|--:|\n| 1 | 2 |\n\nafter  \nmore");
        // A line with a pipe and no row of dashes under it is words.
        assert_eq!(kept("use a | b\nthen c"), "use a | b  \nthen c");
        // A list ends the table.
        stays("| a |\n|---|\n| 1 |\n- item\n- next");
    }

    #[test]
    fn a_block_of_html_a_link_definition_and_indented_code_are_left_as_they_are() {
        stays("<div>\na\nb\n</div>");
        assert_eq!(kept("a\nb\n<div>\nc\nd\n</div>\ne\nf"), "a  \nb\n<div>\nc\nd\n</div>\ne\nf");
        stays("<!-- a\nb -->");
        stays("<pre>\na\nb\n</pre>");
        stays("[a]: https://example.com/a\n[b]: https://example.com/b");
        stays("[^1]: a note\n[^2]: another");
        assert_eq!(kept("text\n\n    code a\n    code b\n\nthen\nmore"), "text\n\n    code a\n    code b\n\nthen  \nmore");
        // Four spaces on a line of a paragraph go on the paragraph.
        assert_eq!(kept("a\n    b\nc"), "a  \n    b  \nc");
        // A link definition in the middle of a paragraph is words.
        assert_eq!(kept("a\n[b]: c\nd"), "a  \n[b]: c  \nd");
    }

    #[test]
    fn a_line_end_inside_a_span_of_code_is_a_blank_of_the_code_and_is_left() {
        stays("use `cargo\ntest` now");
        assert_eq!(kept("use `cargo\ntest` now\nthen"), "use `cargo\ntest` now  \nthen");
        assert_eq!(kept("a `b` c\nd `e` f"), "a `b` c  \nd `e` f");
        stays("a ``b ` c\nd`` e");
        // A tick that is never closed is a tick.
        assert_eq!(kept("a ` b\nc"), "a ` b  \nc");
        // A span cut by a blank line is not one.
        assert_eq!(kept("a `b\nc\n\nd` e"), "a `b  \nc\n\nd` e");
    }

    #[test]
    fn marks_that_run_over_lines_do_not_stop_the_breaks_between_them() {
        assert_eq!(kept("**bold\nmore** words\nthen"), "**bold  \nmore** words  \nthen");
        assert_eq!(kept("[a link\ntext](https://example.com)\nthen"), "[a link  \ntext](https://example.com)  \nthen");
        assert_eq!(kept("a <https://example.com> b\nc"), "a <https://example.com> b  \nc");
    }

    #[test]
    fn words_in_any_script_are_kept_whole() {
        let words = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} a\n\u{5d1}\u{5d2}\u{5d3}\ne\u{301}\u{1f1f7}\u{1f1fa} x\nlast";
        let want = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} a  \n\u{5d1}\u{5d2}\u{5d3}  \ne\u{301}\u{1f1f7}\u{1f1fa} x  \nlast";
        assert_eq!(kept(words), want);
        assert_eq!(kept(&want.replace('\n', "\r\n")), want.replace('\n', "\r\n"));
    }

    #[test]
    fn a_dash_that_stands_out_of_an_item_is_the_next_item_and_not_the_underline_of_the_words_of_this_one() {
        // A stream is cut anywhere, and `-` is the cut that comes between two items of a list: it is an empty item, as it will be one with its words, and the break of the
        // line above it is kept in both.
        assert_eq!(kept("- one\n  two\n-"), "- one  \n  two\n-");
        assert_eq!(kept("- one\n  two\n- "), "- one  \n  two\n- ");
        assert_eq!(kept("- one\n  two\n- three"), "- one  \n  two\n- three");
        // Two dashes or a `=` that stand out of the item are a line of its words that goes on (the library reads them so, for no underline can be a line that goes on).
        assert_eq!(kept("- one\n--"), "- one  \n--");
        assert_eq!(kept("- one\n==="), "- one  \n===");
        // A rule at the edge ends the item and its paragraph keeps its breaks.
        assert_eq!(kept("- one\n  two\n---"), "- one  \n  two\n---");
        // Where the dashes stand in the item, they are the underline of its words, which are one line: nothing is put in.
        stays("- one\n  two\n  ---");
        stays("- one\n  two\n  -");
        stays("1. one\n   two\n   ===");
        // A paragraph that is not in an item has its underline at the edge, also after a list that ended.
        stays("one\ntwo\n-");
        stays("one\ntwo\n===");
        stays("- a\n\nthree\nlines\n-");
        // Five blanks after the marker, and four more than the words of an item stand at, are a block of code: its lines are left as they are.
        stays("-     one\n      two\n-");
        stays("- item:\n\n      cargo build\n      cargo test\n- next");
        assert_eq!(kept("- item:\n  more\n      goes on\n- next"), "- item:  \n  more  \n      goes on\n- next");
    }

    #[test]
    fn what_is_put_in_is_never_put_in_twice() {
        for words in [
            "one\ntwo\nthree",
            "a\nb\n\nc\nd\n```\nx\ny\n```\n- i\n  j\n> q\n> r\n| a |\n|---|\n| 1 |\nTitle\n===\n",
            "one\r\ntwo\r\n",
            "use `a\nb` and c\nd",
        ] {
            let once = kept(words);
            assert_eq!(kept(&once), once, "{words:?}");
        }
    }

    #[test]
    fn what_is_drawn_of_an_answer_that_is_still_coming_is_the_start_of_what_is_drawn_of_it_whole() {
        // A line that is cut is as far as it came: the words of every earlier line are as they will be, with the break that they will have. A cut at a line end has no next line
        // yet (the last line has no break after it), and a cut whose last line has no letter yet (a line end and some blanks, or the marks of a quotation) is the same: the line is
        // not there until its first letter is, so those cuts are not asked. The Thread's list cuts the line end off before it hands the words over, and a line that comes is drawn
        // when its first letter has.
        let whole = "First paragraph, line one\nline two\nline three\n\nSecond, with `code` and **bold**\nmore words\n\n- item one\n  goes on\n- item two\n\n> quoted\n> lines\n\nlast one\nlast two";
        let after = kept(whole);
        for at in (0..=whole.len()).filter(|at| whole.is_char_boundary(*at)) {
            let cut = &whole[..at];
            let last = cut.rsplit('\n').next().unwrap_or_default();
            if cut.contains('\n') && last.trim_start_matches(['>', ' ', '\t']).is_empty() {
                continue;
            }
            let made = kept(cut);
            assert!(after.starts_with(&made), "the start {cut:?} was drawn as {made:?}, which is not the start of {after:?}");
        }
    }

    #[test]
    fn a_text_that_a_stranger_wrote_to_be_slow_is_read_in_bounded_time() {
        let texts = [
            "a\n".repeat(50_000),
            "a\r\n".repeat(50_000),
            "`\n".repeat(20_000),
            "``` `` ` \n".repeat(8_000),
            "> ".repeat(2_000) + &"x\n".repeat(2_000),
            "- ".repeat(20_000) + "\nx\n",
            "|\n".repeat(30_000),
            "a | b\n".repeat(30_000),
            "<a b='x'\n".repeat(20_000),
            "[a]: b\n".repeat(30_000),
            format!("{}\n{}", "`".repeat(30_000), "a\n".repeat(10_000)),
            (1..300).map(|n| format!("{} x\ny\n", "`".repeat(n))).collect::<String>(),
            "\n".repeat(100_000),
        ];
        for (n, text) in texts.iter().enumerate() {
            let began = thread_cpu_time();
            let made = keep_soft_breaks(text);
            let took = thread_cpu_time() - began;
            assert!(made.len() >= text.len(), "text {n} lost bytes");
            assert!(took < LIMIT, "text {n} took {took:?} of thread CPU time");
        }
    }

    #[test]
    fn a_paragraph_of_a_thousand_lines_has_a_break_after_each_but_the_last() {
        let words = (1..=1000).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
        let made = kept(&words);
        assert_eq!(made.matches("  \n").count(), 999);
        assert!(made.ends_with("line 999  \nline 1000"));
        assert_eq!(made.replace("  \n", "\n"), words);
    }
}
