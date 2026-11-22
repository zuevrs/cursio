//! `<details><summary>Title</summary> ... </details>` in what the agent said: a fold, shut unless the tag says `open`, with its summary at the head
//! and what is inside it as blocks of its own (`build227`, L2).
//!
//! The library reads `<details>` and `<summary>` as flat HTML: their lines say no words, so an answer that a person on GitHub sees as a fold was drawn
//! open, the summary and the body one after the other. A fold cannot be had from the library's nodes (a body with a blank line in it is more than one
//! of them), so the lines of a fold are taken out of the answer where it is cut into blocks (`code_blocks::words_blocks`), as a fence and a heading are,
//! before the library sees any of them. `parts` says which bytes of the answer are a fold and which are words; what is left of an answer that has no fold
//! is cut as it always was.

use super::code_blocks::{fence_close, fence_open};
use std::ops::Range;

/// How many folds may stand in one another before the inner ones are left as the words that they were said in.
pub(super) const MOST_DEPTH: usize = 4;

/// The longest summary that is kept, in letters: the head of a fold is one line, and a person's whole page in `<summary>` is no head.
const MOST_SUMMARY: usize = 200;

/// The word that a fold says when its `<details>` has no `<summary>`, as a browser does.
pub(super) const NO_SUMMARY: &str = tr_const!("Details");

/// The longest line that is read for the closing tags that stand in it outside a span of code: a longer one is counted as it stands, which is the
/// same answer for a line that holds no span of code, and costs a pass.
const MOST_SPAN_LINE: usize = 4096;

/// A part of an answer that has at least one `<details>` in it: words, which are cut as always, or a fold.
#[derive(Debug, PartialEq)]
pub(super) enum Part {
    /// The bytes that are words.
    Words(Range<usize>),
    /// A fold: its summary, whether the tag said `open`, and the bytes of what is inside it (cut again, as an answer is, for the blocks of the fold).
    Fold { summary: String, open: bool, body: Range<usize> },
}

/// A line of the answer: where it begins and its words, without its line break.
struct Line<'a> {
    start: usize,
    text: &'a str,
}

fn lines_of(text: &str) -> Vec<Line<'_>> {
    let mut at = 0;
    text.split_inclusive('\n')
        .map(|raw| {
            let line = Line { start: at, text: raw.trim_end_matches(['\n', '\r']) };
            at += raw.len();
            line
        })
        .collect()
}

/// Whether `text` says `<details` anywhere: the look that is made before anything is cut, so that an answer without one is cut as it was.
pub(super) fn may_hold(text: &str) -> bool {
    text.match_indices('<').any(|(at, _)| text.as_bytes().get(at + 1..at + 8).is_some_and(|name| name.eq_ignore_ascii_case(b"details")))
}

/// Whether `bytes` begin with `word`, in either case.
fn starts_with_word(bytes: &[u8], word: &[u8]) -> bool {
    bytes.len() >= word.len() && bytes[..word.len()].eq_ignore_ascii_case(word)
}

/// The place in `bytes` where `word` begins, in either case.
fn find_word(bytes: &[u8], word: &[u8]) -> Option<usize> {
    (0..bytes.len().saturating_sub(word.len() - 1)).find(|&at| starts_with_word(&bytes[at..], word))
}

/// Whether the line opens a fold: up to three spaces and `<details`, then `>`, a space or the end of the line.
fn opens_a_fold(line: &str) -> bool {
    let rest = line.trim_start_matches(' ');
    if line.len() - rest.len() > 3 || !starts_with_word(rest.as_bytes(), b"<details") {
        return false;
    }
    matches!(rest.as_bytes().get(8), None | Some(b'>' | b' ' | b'\t'))
}

/// How many `</details>` the line has outside a span of code (`` `</details>` `` says the tag and ends no fold).
fn closers_in(line: &str) -> usize {
    let bytes = line.as_bytes();
    if find_word(bytes, b"</details>").is_none() {
        return 0;
    }
    let (mut at, mut count) = (0, 0);
    while at < bytes.len() {
        if bytes[at] == b'`' && bytes.len() <= MOST_SPAN_LINE {
            let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
            let mut look = at + run;
            let mut end = None;
            while look < bytes.len() {
                if bytes[look] == b'`' {
                    let there = bytes[look..].iter().take_while(|byte| **byte == b'`').count();
                    if there == run {
                        end = Some(look + there);
                        break;
                    }
                    look += there;
                } else {
                    look += 1;
                }
            }
            at = end.unwrap_or(at + run);
        } else if starts_with_word(&bytes[at..], b"</details>") {
            count += 1;
            at += 10;
        } else {
            at += 1;
        }
    }
    count
}

/// The folds of an answer and the words between them, by the bytes of `text`. One pass over the lines: a fence hides what is in it, an opener is pushed and a
/// closer takes the nearest one that is still open, so that an opener nothing closes is words and does not take the rest of the answer with it, and a fold in
/// a fold is part of the body of the outer one.
pub(super) fn parts(text: &str) -> Vec<Part> {
    let all = lines_of(text);
    let mut fence: Option<String> = None;
    let mut open: Vec<usize> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (at, line) in all.iter().enumerate() {
        if let Some(mark) = &fence {
            if fence_close(line.text, mark) {
                fence = None;
            }
            continue;
        }
        if let Some((mark, _)) = fence_open(line.text) {
            fence = Some(mark);
            continue;
        }
        if opens_a_fold(line.text) {
            open.push(at);
        }
        for _ in 0..closers_in(line.text) {
            if let Some(opener) = open.pop() {
                pairs.push((opener, at));
            }
        }
    }
    // The folds that stand in no other: a fold in a fold is read when the body of the outer one is cut.
    pairs.sort_unstable();
    let mut outer: Vec<(usize, usize)> = Vec::new();
    for (first, last) in pairs {
        if outer.last().is_none_or(|(_, end)| first > *end) {
            outer.push((first, last));
        }
    }
    let mut out = Vec::new();
    let mut words_from = 0;
    for (first, last) in outer {
        // A fold begins at the line that opens it, and the words before it are the ones that stood there.
        let begin = all[first].start;
        if begin < words_from {
            continue;
        }
        let Some(fold) = fold_of(text, &all[first], &all[last]) else { continue };
        if begin > words_from {
            out.push(Part::Words(words_from..begin));
        }
        out.push(fold.0);
        words_from = fold.1;
    }
    if words_from < text.len() {
        out.push(Part::Words(words_from..text.len()));
    }
    out
}

/// The fold that begins at the line `first` and ends at the line `last`, and the byte where the words after it go on. None where the tag of the fold is no
/// whole tag on its line.
fn fold_of(text: &str, first: &Line, last: &Line) -> Option<(Part, usize)> {
    let opening = first.text.trim_start_matches(' ');
    let opening_at = first.start + (first.text.len() - opening.len());
    let tag_end = opening.find('>')?;
    let attributes = &opening[8..tag_end];
    let open = attributes.split_whitespace().any(|word| word.eq_ignore_ascii_case("open") || starts_with_word(word.as_bytes(), b"open="));
    let inside_from = opening_at + tag_end + 1;
    // The last closing tag of the last line is the one that ends the fold, and what follows it on its line is words.
    let closing = find_last_word(last.text.as_bytes(), b"</details>")?;
    let inside_to = last.start + closing;
    if inside_to < inside_from {
        return None;
    }
    let inside = &text[inside_from..inside_to];
    let (summary, body_from) = match summary_of(inside) {
        Some((words, after)) => (words, inside_from + after),
        None => (tr!(NO_SUMMARY).to_string(), inside_from),
    };
    Some((Part::Fold { summary, open, body: body_from..inside_to }, last.start + closing + 10))
}

fn find_last_word(bytes: &[u8], word: &[u8]) -> Option<usize> {
    (0..bytes.len().saturating_sub(word.len() - 1)).rev().find(|&at| starts_with_word(&bytes[at..], word))
}

/// `words` with the tags of inline HTML taken out (`<b>`, `</code>`; a `<br>` is a blank): the head of a fold is one line of plain words, and a tag that stayed in it would be
/// printed as the angle brackets it was written with.
fn without_tags(words: &str) -> String {
    let bytes = words.as_bytes();
    let mut out = String::with_capacity(words.len());
    let mut at = 0;
    while at < words.len() {
        if bytes[at] == b'<'
            && let Some((name, _)) = super::angles::tag_at(bytes, at)
            && let Some(close) = words[at..].find('>')
        {
            if name.eq_ignore_ascii_case("br") {
                out.push(' ');
            }
            at += close + 1;
            continue;
        }
        let width = words[at..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&words[at..at + width]);
        at += width;
    }
    out
}

/// The words of the `<summary>` that begins what is inside a fold, and the byte of `inside` where its tag ends. A summary that a line of the fold has before
/// it (words, then a `<summary>`) is none: the browser does not take it for the fold's own.
fn summary_of(inside: &str) -> Option<(String, usize)> {
    let lead = inside.len() - inside.trim_start().len();
    let rest = &inside[lead..];
    if !starts_with_word(rest.as_bytes(), b"<summary") || !matches!(rest.as_bytes().get(8), Some(b'>' | b' ' | b'\t' | b'\n' | b'\r')) {
        return None;
    }
    let tag_end = rest.find('>')?;
    let words_from = lead + tag_end + 1;
    let close = find_word(&inside.as_bytes()[words_from..], b"</summary>")?;
    let said = without_tags(&inside[words_from..words_from + close]);
    let plain = crate::chat_msgs::plain_of(&said);
    let one_line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = crate::graphemes::head(&one_line, MOST_SUMMARY);
    let summary = if cut.is_empty() { tr!(NO_SUMMARY).to_string() } else { cut.to_string() };
    Some((summary, words_from + close + "</summary>".len()))
}
