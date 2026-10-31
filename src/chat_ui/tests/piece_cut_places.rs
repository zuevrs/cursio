//! The places where `piece_cut` ends a piece (b476, fix151): what makes a row begin with a block, what a span of code or a link is, that a cut
//! never tears a cluster of letters (not even the one that a space makes with the accent after it), and that text with nothing of this in it is
//! cut where it always was, so that an answer that a person has read keeps its seams and no picture of a Thread moves.

use super::*;
use crate::chat_ui::piece_cut::{begins_a_block, piece_end, spans_in};
use crate::testkit::mutate::Rng;
use unicode_segmentation::UnicodeSegmentation;

#[test]
fn a_row_begins_with_a_mark_that_makes_a_block_only_where_the_library_would_read_one() {
    for block in [
        "- a", "+ a", "* a", "-", "1. a", "12) a", "123456789. a", "# a", "###### a", "#", "> a", ">a", "| a |", "``` rust", "~~~", "--- x", "***", "___",
        "===", " a", "    a", "\ta", "\r\n", "\nb", "<div>", "<b>x</b>",
    ] {
        assert!(begins_a_block(block), "{block:?} makes a block of a row");
    }
    for words in [
        "", "-a", "--", "-0.5", "+1", "*bold* and", "**bold**", "_under_ and", "__x__", "=a", "==", "a - b", "3.14 and", "1.5", "1,000", "10 apples", "2nd",
        "1234567890. x", "#hashtag", "####### seven", "`code` and", "``", "~a", "word", "\u{e9}t\u{e9}", "[link](u)", "![alt](u)", "(a)", "$5",
    ] {
        assert!(!begins_a_block(words), "{words:?} is words");
    }
}

#[test]
fn the_spans_of_code_and_the_links_are_found_whole_and_in_order() {
    let place = |text: &str, what: &str| {
        let from = text.find(what).expect("it stands there");
        (from, from + what.len())
    };
    for (text, whole) in [
        ("a `b c` d", vec!["`b c`"]),
        ("a ``b ` c`` d", vec!["``b ` c``"]),
        ("a ```b``` and `c d` e", vec!["```b```", "`c d`"]),
        ("see [the words](https://x.y/z) now", vec!["[the words](https://x.y/z)"]),
        ("a ![the alt text](p.png \"a title\") b", vec!["![the alt text](p.png \"a title\")"]),
        ("[a [b c] d](u) and [e f](v)", vec!["[a [b c] d](u)", "[e f](v)"]),
        // A run of ticks that meets none of its size leaves the ticks in it to pair among themselves, as the library reads them.
        ("a ``b ` c` d", vec!["` c`"]),
        ("a `b\nc` d", vec!["`b\nc`"]),
    ] {
        assert_eq!(spans_in(text, text.len()), whole.iter().map(|what| place(text, what)).collect::<Vec<_>>(), "{text:?}");
    }
    for text in ["a ` b c", "a `b c", "a [b c] d", "a [b c](d", "a \\`b c\\` d", "a `b\n\nc` d", "a [b\n\nc](d)", "[a](b", "a ![b c] d", "]( ) [", ""] {
        assert_eq!(spans_in(text, text.len()), vec![], "{text:?} has no span");
    }
    // A span is as long as a span of words is: one that is much longer is plain words, and the marks that close nothing are not looked past.
    let long = format!("`{}`", "x ".repeat(600));
    assert_eq!(spans_in(&long, long.len()), vec![], "a span of {} bytes is words", long.len());
    let near = format!("`{}`", "x ".repeat(490));
    assert_eq!(spans_in(&near, near.len()), vec![(0, near.len())]);
    // What begins at or after `opens` is no span of this piece, though what closes a span that began before it may stand after it.
    let text = "a `b c` and `d e` f";
    assert_eq!(spans_in(text, 5), vec![(2, 7)]);
    assert_eq!(spans_in(text, 2), vec![]);
}

/// Where a piece ended before `piece_cut`: the last blank line of the second half, else the last line end, else the last space, else the end.
fn old_end(text: &str, most: usize) -> usize {
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let window = &text[..end];
    window
        .rfind("\n\n")
        .map(|at| at + 2)
        .filter(|cut| *cut >= end / 2)
        .or_else(|| window.rfind('\n').map(|at| at + 1))
        .or_else(|| window.rfind(' ').map(|at| at + 1))
        .unwrap_or(end)
}

#[test]
fn text_with_no_mark_in_it_is_cut_where_it_always_was() {
    let words = ["alpha", "be", "gamma", "d", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu"];
    for seed in 1..=40u64 {
        let mut rng = Rng::new(seed);
        let mut text = String::new();
        while text.len() < 70_000 {
            text.push_str(words[rng.below(words.len())]);
            text.push_str(match rng.below(60) {
                0 => "\n\n",
                1..=3 => "\n",
                _ => " ",
            });
        }
        let mut rest = text.as_str();
        let mut pieces = 0;
        while rest.len() > MOST_PIECE {
            let (new, old) = (piece_end(rest, MOST_PIECE), old_end(rest, MOST_PIECE));
            assert_eq!(new, old, "seed {seed}, piece {pieces}: it ends at {new}, and it did at {old}");
            rest = &rest[new..];
            pieces += 1;
        }
        assert!(pieces >= 4, "seed {seed}: {pieces} pieces");
    }
}

#[test]
fn a_cut_tears_no_cluster_and_is_never_at_the_start_or_past_the_room_whatever_the_text() {
    let accent = "\u{301}";
    let marks = ["a", "\u{e9}", "\u{436}", "\u{65e5}", "\u{1f600}", "\u{1f468}\u{200d}\u{1f469}", "\u{1f1eb}\u{1f1f7}", accent, "\u{200d}", " ", "  ", "\n", "\n\n", "`", "[", "](", ")", "- ", "# ", "\\"];
    for seed in 1..=300u64 {
        let mut rng = Rng::new(seed);
        let mut text = String::new();
        let size = 40 + rng.below(160);
        while text.len() < size {
            text.push_str(marks[rng.below(marks.len())]);
        }
        let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
        for most in [7, 16, 25, 33] {
            if text.len() <= most {
                continue;
            }
            let cut = piece_end(&text, most);
            assert!(cut >= 1 && cut <= most, "seed {seed}, room {most}: the piece ends at {cut} in {text:?}");
            assert!(text.is_char_boundary(cut), "seed {seed}, room {most}: {cut} is inside a char of {text:?}");
            // A cluster that is longer than the room by itself has to be torn; no other is.
            if !crate::graphemes::head_bytes(&text, most).is_empty() {
                assert!(edges.contains(&cut), "seed {seed}, room {most}: the piece ends at {cut}, inside a cluster of {text:?}");
            }
        }
    }
    // The space that has an accent after it is one cluster with it: the place after the space is not an edge, and no row begins there.
    let text = format!("aaaa bbbb {accent}cccc dddd eeee");
    assert!(text.graphemes(true).any(|cluster| cluster == format!(" {accent}")), "the space and the accent are one cluster");
    assert_eq!(piece_end(&text, 14), 5, "the cut is at the space before, not between a space and its accent");
}
