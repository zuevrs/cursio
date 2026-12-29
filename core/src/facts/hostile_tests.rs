//! Text that is not ASCII, put through what cuts the facts of a project to a line (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

/// Cutting at the end: no more letters than asked for, what is kept is the start of the text, and it ends where a whole cluster does.
#[test]
fn a_cut_at_the_end_is_between_clusters_and_is_the_start_of_the_text() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most, &cut_chars(text, most)));
}

/// The two halves of a cut in the middle are what fits of the start and of the end in the room each has, as whole clusters (`graphemes`):
/// this was a count of letters from each end, which cut a family of emoji after its first member.
#[test]
fn a_cut_in_the_middle_keeps_the_start_and_the_end_of_the_text_between_whole_clusters() {
    hostile::each_cut(12, |text, most| {
        let out = cut_middle(text, most);
        assert!(out.chars().count() <= most, "{out:?} is longer than {most}");
        if text.chars().count() > most && most >= 2 {
            let (head, tail) = ((most - 1).div_ceil(2), (most - 1) / 2);
            let (start, end) = (crate::graphemes::head(text, head), crate::graphemes::tail(text, tail));
            assert_eq!(out, format!("{start}\u{2026}{end}"));
            hostile::assert_whole_start(text, start);
            hostile::assert_whole_end(text, end);
        }
    });
}

/// A family of emoji is seven letters joined and a flag is two: a cut that lands inside one leaves it out, and the room it would have
/// taken is not given to what comes after it.
#[test]
fn a_family_or_a_flag_at_the_cut_is_kept_whole_or_left_out() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let text = format!("ab{family}cd efgh");
    assert_eq!(cut_chars(&text, 10), format!("ab{family}\u{2026}"), "the two letters and the family are the nine that are kept");
    assert_eq!(cut_chars(&text, 9), "ab\u{2026}", "eight are kept: the family would need nine with the two before it, and it is left out");
    assert_eq!(cut_chars(&text, 6), "ab\u{2026}");
    let flags = "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5} flags";
    assert_eq!(cut_chars(flags, 6), "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{2026}");
    assert_eq!(cut_chars(flags, 4), "\u{1F1F7}\u{1F1FA}\u{2026}", "three are kept, and a third letter would be the first of another flag");
    // The middle of a branch name that has a family at each end keeps each of them whole or not at all: 26 letters, a half of 8 and a half of 7.
    let branch = format!("{family}-login-form-{family}");
    assert_eq!(cut_middle(&branch, 16), format!("{family}-\u{2026}{family}"));
    assert_eq!(cut_middle(&branch, 15), format!("{family}\u{2026}{family}"));
    assert_eq!(cut_middle(&branch, 14), format!("{family}\u{2026}"), "the end has 6 letters of room and the family needs 7: it is left out");
    assert_eq!(cut_middle(&branch, 8), "\u{2026}", "neither half has room for a family");
}

#[test]
fn the_end_of_a_sentence_is_a_place_between_letters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("{text}."), format!("{text}. Next one."), format!("{text}! \u{414}\u{430}\u{43b}\u{44c}\u{448}\u{435}"), format!("e.g. {text}? 42")] {
            if let Some(end) = end_of_sentence(&said) {
                assert!(end <= said.len() && said.is_char_boundary(end), "{end} in {said:?}");
            }
        }
    });
}

#[test]
fn a_head_file_that_says_anything_is_a_head_or_unknown_and_never_a_panic() {
    hostile::each_cut(0, |text, _| {
        for file in [text.to_string(), format!("ref: refs/heads/{text}"), format!("{text}{}", "a".repeat(40)), format!("{}{text}", "a".repeat(39)), format!("{}\n{text}", "0".repeat(40))] {
            let _ = parse_head(&file);
        }
    });
}
