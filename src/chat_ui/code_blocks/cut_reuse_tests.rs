//! The cut of the words of an answer is the one that the long way gives, however it was come to: the lines of a paragraph put together once, the half of a fence read from the last line first, and
//! the cut that stands when an answer stops being written and nothing was held back of it.

use super::cut_costs_tests::{code, markdown, ordinary, unicode};
use super::*;
use crate::testkit::alloc::asked_by;
use std::borrow::Cow;

/// Every list of lines of up to `longest` of the `alphabet`: the empty one, those of one line, of two, and so on.
fn every_list<'a>(alphabet: &[&'a str], longest: usize) -> Vec<Vec<&'a str>> {
    let mut all: Vec<Vec<&str>> = vec![Vec::new()];
    let mut layer: Vec<Vec<&str>> = vec![Vec::new()];
    for _ in 0..longest {
        layer = layer
            .iter()
            .flat_map(|lines| {
                alphabet.iter().map(move |line| {
                    let mut more = lines.clone();
                    more.push(*line);
                    more
                })
            })
            .collect();
        all.extend(layer.iter().cloned());
    }
    all
}

/// What `flush_prose` did before it put the words together once: the lines joined, and then copied without the blank ends.
pub(super) fn flushed_before(prose: &mut Vec<Cow<str>>, out: &mut Vec<Block>) {
    let joined = prose.join("\n");
    if !joined.trim().is_empty() {
        out.push(Block::Prose(joined.trim_matches('\n').to_string()));
    }
    prose.clear();
}

/// What `without_half_a_fence` did before it read the last line first: every line before the last was read for the fence that is open.
pub(super) fn half_a_fence_before(text: &str) -> &str {
    let (head, last) = text.split_at(text.rfind('\n').map_or(0, |at| at + 1));
    let mut open: Option<String> = None;
    for line in head.lines() {
        open = match open {
            Some(fence) if fence_close(line, &fence) => None,
            Some(fence) => Some(fence),
            None => fence_open(line).map(|(fence, _)| fence),
        };
    }
    let Some(fence) = open else { return text };
    let (marks, mark) = (last.trim(), fence.chars().next().unwrap_or('`'));
    if marks.len() < fence.len() && marks.chars().all(|ch| ch == mark) { head } else { text }
}

#[test]
fn lines_are_gathered_into_a_block_as_they_were_whatever_the_blank_lines_at_its_ends() {
    let alphabet = ["", " ", "\t", "a", " b", "c ", "\r", "d\re"];
    let lists = every_list(&alphabet, 5);
    assert!(lists.len() > 30_000);
    for lines in lists {
        let lines: Vec<Cow<str>> = lines.into_iter().map(Cow::Borrowed).collect();
        let (mut now, mut before) = (Vec::new(), Vec::new());
        flush_prose(&mut lines.clone(), &mut now);
        flushed_before(&mut lines.clone(), &mut before);
        assert_eq!(now, before, "the lines {lines:?}");
    }
}

#[test]
fn lines_that_a_mark_was_added_to_are_gathered_as_they_were() {
    let mut lines: Vec<Cow<str>> = vec![Cow::Borrowed(""), Cow::Owned(String::from("a \\- b")), Cow::Borrowed(""), Cow::Borrowed("tail"), Cow::Borrowed("")];
    let (mut now, mut before) = (Vec::new(), Vec::new());
    flush_prose(&mut lines.clone(), &mut now);
    flushed_before(&mut lines, &mut before);
    assert_eq!(now, before);
    assert_eq!(now, vec![Block::Prose("a \\- b\n\ntail".to_string())]);
}

#[test]
fn half_of_the_fence_at_the_end_of_the_words_is_dropped_as_it_was() {
    let alphabet = ["```", "``", "`", "~~~", "~", "````", "```rust", "x", "", "  "];
    let lists = every_list(&alphabet, 5);
    assert!(lists.len() > 100_000);
    for lines in lists {
        for end in ["", "\n"] {
            let text = format!("{}{end}", lines.join("\n"));
            assert_eq!(without_half_a_fence(&text), half_a_fence_before(&text), "the words {text:?}");
        }
    }
}

/// The ends that an answer that is being written may have, and what each holds back of it.
fn ends() -> Vec<(&'static str, &'static str)> {
    vec![
        ("a last line that has an end", "The last line has an end.\n"),
        ("words with no end", "The last line has no end"),
        ("a bold mark that is open", "The last line has **bold that is not"),
        ("a code span that is open", "The last line has `code that is not"),
        ("an address that is not whole", "See [the docs](https://exa"),
        ("half the mark that closes a fence", "```rust\nfn main() {\n``"),
        ("the mark that closes a fence", "```rust\nfn main() {\n```"),
        ("a fence that is open", "```rust\nfn main() {\n"),
        ("an angle bracket", "<"),
        ("the beginning of a call", "<tool_ca"),
        ("a call that is open", "<tool_call>\n{\"a\": 1}"),
        ("a type with angle brackets in the last line", "The type is Vec<u8> and no more"),
        ("the head of a table", "| a | b |"),
        ("a table", "| a | b |\n|---|---|\n| 1 | 2 |"),
        ("the mark of a list", "- "),
        ("the mark of a heading", "##"),
        ("the mark of a quotation", ">"),
        ("blank lines", "Last words.\n\n\n"),
        ("spaces", "Last words.\n   "),
        ("display math that is open", "$$ x = 1"),
    ]
}

/// The starts of answers: what comes before the end.
fn starts() -> Vec<(&'static str, String)> {
    vec![
        ("markdown", markdown(30 * 1024)),
        ("code with angle brackets", code(30 * 1024)),
        ("words of several scripts", unicode(30 * 1024)),
        ("lines that end in a carriage return", markdown(30 * 1024).replace('\n', "\r\n")),
        ("a short answer", ordinary(3)),
    ]
}

/// Whether two entries of the cache cut the words the same way.
fn same_cut(a: &CachedSaid, b: &CachedSaid) -> bool {
    a.cut_len == b.cut_len && a.split == b.split && a.ends_open == b.ends_open && a.block_sigs == b.block_sigs && format!("{:?}", a.blocks) == format!("{:?}", b.blocks)
}

/// `text` cut while the answer is in the state `from`, and then in the other: the entry that the second cut makes and what it asked of the allocator, and the entry that the long way makes of
/// the same words in that state, from nothing.
fn cut_after_a_change(text: &str, from: bool) -> (CachedSaid, u64, CachedSaid) {
    let writing = |on: bool| if on { Some(0) } else { None };
    let cache = SaidCache::default();
    cache.set_writing(writing(from));
    ensure_said(&cache, 0, text);
    cache.set_writing(writing(!from));
    let (now, asked) = asked_by(|| ensure_said(&cache, 0, text));
    let fresh = SaidCache::default();
    fresh.set_writing(writing(!from));
    (now, asked, ensure_said(&fresh, 0, text))
}

#[test]
fn the_cut_when_an_answer_stops_being_written_is_the_cut_that_its_words_make() {
    let (mut differ, mut reused) = (0, 0);
    for (start_name, start) in starts() {
        for (end_name, end) in ends() {
            let text = format!("{start}{end}");
            for from in [true, false] {
                let (now, asked, fresh) = cut_after_a_change(&text, from);
                assert!(same_cut(&now, &fresh), "the words of {start_name} that end in {end_name}, from being written: {from}");
                // The cut that was made in the other state may not be the same, so the test says that it was not always.
                let cache = SaidCache::default();
                cache.set_writing(if from { Some(0) } else { None });
                let before = ensure_said(&cache, 0, &text);
                differ += usize::from(!same_cut(&before, &now));
                reused += usize::from(asked < text.len() as u64 / 4);
            }
        }
    }
    assert!(differ >= 10, "what is held back of an answer changes its cut in some of these: {differ}");
    assert!(reused >= 20, "and in others nothing is held back, and the cut stands: {reused}");
}

#[test]
fn the_cut_that_stands_is_the_one_that_the_split_into_rows_gives() {
    for (start_name, start) in starts() {
        for (end_name, end) in ends() {
            let text = format!("{start}{end}");
            let cache = SaidCache::default();
            cache.set_writing(Some(0));
            ensure_split_said(&cache, 0, &text);
            cache.set_writing(None);
            let now = ensure_split_said(&cache, 0, &text);
            let fresh = SaidCache::default();
            let long_way = ensure_split_said(&fresh, 0, &text);
            match (now, long_way) {
                (Some(now), Some(long_way)) => assert!(same_cut(&now, &long_way), "{start_name}, {end_name}"),
                (None, None) => {}
                (now, long_way) => panic!("{start_name}, {end_name}: {} and {}", now.is_some(), long_way.is_some()),
            }
        }
    }
}

#[test]
fn an_answer_that_stops_being_written_is_not_cut_again_when_nothing_was_held_back() {
    for (name, start) in [("markdown", markdown(256 * 1024)), ("code with angle brackets", code(256 * 1024)), ("words of several scripts", unicode(256 * 1024))] {
        let text = format!("{start}And these are the last words of the answer.\n");
        let cache = SaidCache::default();
        cache.set_writing(Some(0));
        let (written, cold) = asked_by(|| ensure_said(&cache, 0, &text));
        cache.set_writing(None);
        let (done, again) = asked_by(|| ensure_said(&cache, 0, &text));
        assert!(same_cut(&written, &done), "{name}");
        assert!(cold > text.len() as u64, "{name}: the first cut reads and copies the words ({cold} bytes asked)");
        assert!(again * 200 < cold, "{name}: the cut that stands is not made again: {again} bytes asked, the first cut asked {cold}");
        // The rows are drawn from the entry that stands, and are asked of the cache again and again with the words as they are.
        let (_, asked) = asked_by(|| said_for_draw(&cache, 0, &text));
        assert!(asked * 200 < cold, "{name}: {asked} bytes asked to draw a row");
    }
}

#[test]
fn an_answer_that_holds_something_back_is_cut_again_when_it_stops_being_written() {
    let text = format!("{}The last line has **bold that is not closed", markdown(64 * 1024));
    let cache = SaidCache::default();
    cache.set_writing(Some(0));
    let written = ensure_said(&cache, 0, &text);
    cache.set_writing(None);
    let (done, asked) = asked_by(|| ensure_said(&cache, 0, &text));
    assert!(!same_cut(&written, &done), "the words as they were said are not the words as they were drawn while they came");
    assert!(asked > text.len() as u64, "the whole answer is read and cut again: {asked} bytes asked");
}

#[test]
fn other_words_of_the_same_length_are_never_taken_for_the_ones_that_were_cut() {
    let text = format!("{}The words end here.\n", markdown(64 * 1024));
    let other = text.replacen("Section 3\n", "Section 4\n", 1);
    assert_eq!(text.len(), other.len());
    assert_ne!(text, other);
    let cache = SaidCache::default();
    cache.set_writing(Some(0));
    ensure_said(&cache, 0, &text);
    cache.set_writing(None);
    let now = ensure_said(&cache, 0, &other);
    let fresh = SaidCache::default();
    assert!(same_cut(&now, &ensure_said(&fresh, 0, &other)));
    assert!(format!("{:?}", now.blocks).contains("Section 4"));
}

#[test]
fn short_answers_are_cut_as_they_were_in_both_states() {
    for turn in 0..40 {
        let text = ordinary(turn);
        for from in [true, false] {
            let (now, _, fresh) = cut_after_a_change(&text, from);
            assert!(same_cut(&now, &fresh), "answer {turn}, from being written: {from}");
            assert!(!now.split, "a short answer is one row");
        }
    }
}
