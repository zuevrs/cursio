//! What a pick of his words copies, held against its source. The text is the one thing that is true: what is copied is a slice of it, made from the two places that the pointer had, whichever way the drag went
//! and wherever the places fell (inside a letter, past the end, nowhere). The answers that these tests wait for come from `covering`, which walks the clusters of the text one by one and shares nothing with the
//! pick (which searches the edges that it read once), so that the two can agree only by both being right.

use super::*;
use crate::testkit::hostile;
use unicode_segmentation::UnicodeSegmentation;

fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
    HisPick::new(0, text.to_string().into(), anchor, cursor, false)
}

/// Every place where the pointer can be in `text` (the start of each char, and the end), thinned to about `most` of them for a long text: the last few are always kept, where a text ends.
fn places(text: &str, most: usize) -> Vec<usize> {
    let all: Vec<usize> = text.char_indices().map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
    if all.len() <= most {
        return all;
    }
    let mut kept: Vec<usize> = all.iter().copied().step_by(all.len() / most + 1).collect();
    kept.extend(all.iter().rev().take(4));
    kept
}

/// What a pick between the places `anchor` and `cursor` is, said from the start: from the cluster that holds the first byte that the pointer covered to the end of the one that holds the last. A place inside a
/// char is the char's, a place past the end is the end, and a press that did not move covers nothing.
fn covering(text: &str, anchor: usize, cursor: usize) -> Range<usize> {
    let len = text.len();
    let (low, high) = (anchor.min(cursor).min(len), anchor.max(cursor).min(len));
    let char_start = |at: usize| (0..=at).rev().find(|place| text.is_char_boundary(*place)).unwrap_or(0);
    if low == high {
        return char_start(low)..char_start(low);
    }
    let (first, last) = (char_start(low), char_start(high - 1));
    let mut found = (0, len);
    for (at, cluster) in text.grapheme_indices(true) {
        if at <= first && first < at + cluster.len() {
            found.0 = at;
        }
        if at <= last && last < at + cluster.len() {
            found.1 = at + cluster.len();
        }
    }
    found.0..found.1
}

/// The corpus of hostile texts, and the shapes that people paste into a message of theirs: code with its way in, a Windows file, a line of a few letters of each width, a text of nothing.
fn corpus() -> Vec<(&'static str, String)> {
    let mut all = hostile::texts();
    all.push(("code", "fn main() {\n    let x = 1;\n\n\treturn x;\n}\n".to_string()));
    all.push(("windows_lines", "one\r\n\r\ntwo\r\nthree\r\n".to_string()));
    all.push(("widths", "a\u{e9}\u{65e5}\u{1f600}b".to_string()));
    all
}

#[test]
fn what_is_copied_from_every_text_of_the_corpus_is_the_slice_that_the_clusters_under_the_pointer_make() {
    let mut compared = 0;
    for (name, text) in corpus() {
        let spots: Vec<usize> = places(&text, 36).into_iter().chain([text.len() + 1, usize::MAX]).collect();
        for &anchor in &spots {
            for &cursor in &spots {
                let held = pick(&text, anchor, cursor);
                let (range, want) = (held.range(), covering(&text, anchor, cursor));
                assert_eq!(range, want, "`{name}`: a pick from {anchor} to {cursor}");
                assert_eq!(held.words(), &text[want.clone()], "`{name}`: what is copied from {anchor} to {cursor} is the source's own bytes");
                // Nothing that the pointer covered is left out: the range holds both places, as far as the text has them.
                let (low, high) = (anchor.min(cursor).min(text.len()), anchor.max(cursor).min(text.len()));
                if low < high {
                    assert!(range.start <= low && high <= range.end, "`{name}`: {range:?} holds what lies between {low} and {high}");
                }
                compared += 1;
            }
        }
    }
    assert!(compared > 20_000, "the corpus gave a good many picks: {compared}");
}

#[test]
fn a_drag_backwards_copies_what_the_same_drag_forwards_does() {
    for (name, text) in corpus() {
        let spots = places(&text, 24);
        for &a in &spots {
            for &b in &spots {
                let (forward, backward) = (pick(&text, a.min(b), a.max(b)), pick(&text, a.max(b), a.min(b)));
                assert_eq!((forward.range(), forward.words()), (backward.range(), backward.words()), "`{name}`: between {a} and {b}");
            }
        }
    }
}

#[test]
fn a_drag_that_leaves_the_message_takes_the_rest_of_it_whichever_edge_it_went_out_by() {
    // The layout answers a pointer above or below the words with the nearest place of them: the start, or the end. A press in the middle of a message of his that is dragged up out of it, or down, over
    // the rows of other messages, is the words from the press to the start, or to the end; and from one end of it to the other, all of them.
    let text = "first line\nsecond line\n\nlast line ";
    let middle = text.find("second").unwrap() + 3;
    assert_eq!(pick(text, middle, 0).words(), "first line\nsec", "out by the top");
    assert_eq!(pick(text, middle, text.len()).words(), "ond line\n\nlast line ", "out by the bottom");
    assert_eq!(pick(text, 0, text.len()).words(), text, "from the start to the end is every byte, the blanks at the end too");
    assert_eq!(pick(text, text.len(), 0).words(), text, "and the other way");
}

#[test]
fn a_press_that_did_not_move_selects_nothing_wherever_it_stood() {
    for (name, text) in corpus() {
        // Every byte of a short text, the places inside a letter among them; a thinned set of the places of a long one.
        let spots: Vec<usize> = if text.len() <= 48 { (0..=text.len()).collect() } else { places(&text, 40) };
        for at in spots.into_iter().chain([text.len() + 1, usize::MAX]) {
            let held = pick(&text, at, at);
            let range = held.range();
            assert!(range.is_empty() && held.words().is_empty(), "`{name}`: a press at {at} that did not move selected {range:?}");
            assert!(text.is_char_boundary(range.start), "`{name}`: the caret of a press at {at} is inside a char: {range:?}");
        }
    }
}

#[test]
fn two_places_inside_one_letter_take_the_letter_and_two_that_are_the_same_place_take_nothing() {
    // The pointer gives places at the edges of letters; these are the places that a script, or a hand that wavers, could still give.
    for letter in ["\u{e9}", "\u{65e5}", "\u{1f600}"] {
        let text = format!("a{letter}b");
        let inside = 1..=1 + letter.len();
        for from in inside.clone() {
            for to in inside.clone() {
                let held = pick(&text, from, to);
                if from == to {
                    assert!(held.words().is_empty(), "{letter:?}: twice the place {from} selects nothing");
                } else {
                    assert_eq!(held.words(), letter, "{letter:?}: the places {from} and {to} are in one letter");
                }
            }
        }
    }
}

#[test]
fn a_message_with_no_words_has_nothing_to_select_at_any_place() {
    for (anchor, cursor) in [(0, 0), (0, 1), (3, 9), (usize::MAX, 0), (0, usize::MAX), (usize::MAX, usize::MAX)] {
        let held = pick("", anchor, cursor);
        assert_eq!((held.range(), held.words()), (0..0, ""), "from {anchor} to {cursor}");
    }
    assert_eq!(word_at("", 0), (0, 0));
    assert_eq!(word_at("", usize::MAX), (0, 0), "a double press where no word is, nowhere");
}

#[test]
fn a_place_past_the_end_is_the_end_for_a_double_press_too() {
    for (name, text) in corpus() {
        assert_eq!(word_at(&text, usize::MAX), word_at(&text, text.len()), "`{name}`");
        assert_eq!(word_at(&text, text.len() + 1), word_at(&text, text.len()), "`{name}`");
        let (from, to) = word_at(&text, text.len());
        assert!(from <= to && to <= text.len() && text.is_char_boundary(from), "`{name}`: ({from}, {to})");
    }
}

#[test]
fn ordinary_words_are_copied_as_they_always_were() {
    let text = "Fix the build, then run the tests.";
    assert_eq!(pick(text, 4, 7).words(), "the");
    assert_eq!(pick(text, 7, 4).words(), "the");
    assert_eq!(pick(text, 0, text.len()).words(), text);
    assert_eq!(pick(text, 9, 9).words(), "");
    assert_eq!(word_at(text, 6), (4, 7));
    assert_eq!(word_at(text, 7), (7, 8), "the blank after a word is a run of its own");
    assert_eq!(word_at(text, 12), (8, 13), "`build`");
    assert_eq!(word_at(text, 13), (13, 14), "a comma is a run of its own");
    assert_eq!(word_at(text, 14), (14, 15), "and so is the blank after it");
    let end = text.len() - 1;
    assert_eq!(&text[word_at(text, end).0..word_at(text, end).1], ".", "a full stop is a run of its own");
}
