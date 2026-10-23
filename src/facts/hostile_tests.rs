//! Text that is not ASCII, put through what cuts the facts of a project to a line (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

/// Cutting at the end: no more letters than asked for, and what is kept is the start of the text.
#[test]
fn a_cut_at_the_end_is_between_letters_and_is_the_start_of_the_text() {
    hostile::each_cut(12, |text, most| hostile::assert_cut(text, most, &cut_chars(text, most)));
}

#[test]
fn a_cut_in_the_middle_keeps_the_start_and_the_end_of_the_text() {
    hostile::each_cut(12, |text, most| {
        let out = cut_middle(text, most);
        assert!(out.chars().count() <= most, "{out:?} is longer than {most}");
        if text.chars().count() > most && most >= 2 {
            let (out, text): (Vec<char>, Vec<char>) = (out.chars().collect(), text.chars().collect());
            let (head, tail) = ((most - 1).div_ceil(2), (most - 1) / 2);
            assert_eq!(out[..head], text[..head]);
            assert_eq!(out[head], '\u{2026}');
            assert_eq!(out[out.len() - tail..], text[text.len() - tail..]);
        }
    });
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
