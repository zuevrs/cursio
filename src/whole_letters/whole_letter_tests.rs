//! The letters that a key that goes by one letter must take whole (`edge_before`, `edge_after`, `whole_letter`): a family of emoji, a flag, an emoji with a skin tone, a letter with an accent
//! that is a char of its own, a Hangul syllable written as its three jamo. A key that steps by one `char` takes the last member of a family and leaves the rest, then the joiner that nothing
//! shows (a key that seems to do nothing), and leaves half of a flag that is drawn as a letter in a box. What the logic owes is where such a letter begins and ends, whatever stands beside it and
//! wherever the caret is, and that a plain letter is none of its business: the field's own keys take those whole.

use super::*;
use crate::graphemes::is_edge;
use crate::testkit::hostile;

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const FLAG: &str = "\u{1F1F7}\u{1F1FA}";
const THUMB: &str = "\u{1F44D}\u{1F3FD}";
const ACCENTED: &str = "e\u{301}";
const HANGUL: &str = "\u{1112}\u{1161}\u{11AB}";
const LETTERS: [&str; 5] = [FAMILY, FLAG, THUMB, ACCENTED, HANGUL];

#[test]
fn a_letter_of_several_chars_is_taken_whole_from_behind_the_caret_and_from_in_front_of_it() {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let (start, end) = (2, 2 + letter.len());
        assert_eq!(whole_letter(&text, end, true), Some(start..end), "behind the caret: {letter:?}");
        assert_eq!(whole_letter(&text, start, false), Some(start..end), "in front of the caret: {letter:?}");
        assert_eq!(whole_letter(&text, start, true), None, "what is behind the caret is `b`, one char: {letter:?}");
        assert_eq!(whole_letter(&text, end, false), None, "what is in front of the caret is `c`, one char: {letter:?}");
    }
}

#[test]
fn two_letters_side_by_side_are_two_letters_and_a_flag_letter_alone_is_one_char() {
    let two_flags = format!("{FLAG}\u{1F1FA}\u{1F1F8}");
    let (middle, end) = (FLAG.len(), two_flags.len());
    assert_eq!(whole_letter(&two_flags, end, true), Some(middle..end), "the second flag, and not the pair of its letter and the first flag's last");
    assert_eq!(whole_letter(&two_flags, middle, true), Some(0..middle), "the first flag");
    assert_eq!(whole_letter(&two_flags, middle, false), Some(middle..end), "the second flag, from between them");
    assert_eq!(whole_letter(&two_flags, 0, false), Some(0..middle), "the first flag, from before it");
    let odd = format!("{FLAG}\u{1F1FA}");
    assert_eq!(whole_letter(&odd, odd.len(), true), None, "a flag letter with no mate is one char");
    let family_and_thumb = format!("{FAMILY}{THUMB}");
    assert_eq!(whole_letter(&family_and_thumb, FAMILY.len(), true), Some(0..FAMILY.len()));
    assert_eq!(whole_letter(&family_and_thumb, FAMILY.len(), false), Some(FAMILY.len()..family_and_thumb.len()));
}

#[test]
fn plain_letters_and_the_ends_of_a_text_are_left_to_the_fields_own_keys() {
    for text in ["", "a", "abc", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", "caf\u{e9}", "\u{65e5}\u{672c}\u{8a9e}", "line\nline", "\u{1F600}x"] {
        for caret in 0..=text.len() {
            if !text.is_char_boundary(caret) {
                continue;
            }
            assert_eq!(whole_letter(text, caret, true), None, "{text:?} behind {caret}");
            assert_eq!(whole_letter(text, caret, false), None, "{text:?} in front of {caret}");
        }
    }
}

#[test]
fn a_caret_inside_a_letter_goes_to_its_edges_and_a_place_that_is_no_char_is_never_a_panic() {
    let text = format!("a{FAMILY}b");
    let family = 1..1 + FAMILY.len();
    for inside in (family.start + 1)..family.end {
        if !text.is_char_boundary(inside) {
            continue;
        }
        assert_eq!(edge_before(&text, inside), family.start, "back from inside the family, at {inside}");
        assert_eq!(edge_after(&text, inside), family.end, "on from inside the family, at {inside}");
    }
    for at in 0..=text.len() + 4 {
        let (before, after) = (edge_before(&text, at), edge_after(&text, at));
        assert!(before <= at.min(text.len()) && after >= at.min(text.len()), "the edges of {at} are around it: {before} and {after}");
        assert!(text.is_char_boundary(before) && text.is_char_boundary(after), "the edges of {at} are places between chars: {before} and {after}");
    }
    assert_eq!(edge_before(&text, text.len() + 4), text.len() - 1, "a place past the end is the end");
    assert_eq!(edge_after(&text, text.len() + 4), text.len());
    assert_eq!((edge_before("", 0), edge_after("", 0)), (0, 0));
    assert_eq!(whole_letter(&text, text.len() + 4, true), None, "past the end the letter behind is `b`");
}

#[test]
fn a_letter_in_a_text_of_millions_of_chars_and_a_letter_of_a_thousand_marks_are_found_whole() {
    let long = format!("{}{FAMILY}{}", "a".repeat(2_000_000), "b".repeat(2_000_000));
    let family = 2_000_000..2_000_000 + FAMILY.len();
    assert_eq!(whole_letter(&long, family.end, true), Some(family.clone()));
    assert_eq!(whole_letter(&long, family.start, false), Some(family));
    let zalgo = format!("a{}", "\u{301}".repeat(1000));
    assert_eq!(whole_letter(&zalgo, zalgo.len(), true), Some(0..zalgo.len()), "a base letter with a thousand marks is one letter");
    assert_eq!(whole_letter(&zalgo, 0, false), Some(0..zalgo.len()));
}

#[test]
fn a_key_that_takes_one_letter_at_a_time_empties_any_text_and_never_leaves_half_of_a_letter() {
    let mut texts: Vec<String> = hostile::texts().into_iter().map(|(_, text)| text).collect();
    texts.extend(LETTERS.iter().map(|letter| format!("x{letter}y{letter}{letter}")));
    for original in texts {
        let mut text = original.clone();
        let mut presses = 0;
        while !text.is_empty() {
            let caret = text.len();
            let taken = whole_letter(&text, caret, true).unwrap_or_else(|| {
                // The field's own key: one char.
                let start = text.char_indices().next_back().map_or(0, |(at, _)| at);
                start..caret
            });
            assert!(taken.start < taken.end && taken.end == caret, "a press takes something behind the caret: {taken:?} of {text:?}");
            text.replace_range(taken, "");
            presses += 1;
            assert!(presses <= original.chars().count(), "a press never takes less than a char: {original:?}");
            // What is left is whole letters: the edge of its end is an edge of the clusters of the original text.
            assert!(original.starts_with(&text), "what is left of {original:?} is its start: {text:?}");
            assert!(is_edge(&original, text.len()), "a letter was torn in {original:?}: it was cut at {}", text.len());
        }
    }
}

#[test]
fn a_place_inside_a_letter_is_told_from_one_between_letters_and_the_ends_of_a_text_are_between() {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let (start, end) = (2, 2 + letter.len());
        for at in 0..=text.len() {
            if !text.is_char_boundary(at) {
                continue;
            }
            let between = at <= start || at >= end;
            assert_eq!(inside_a_letter(&text, at), !between, "{letter:?}: at {at} of {}", text.len());
        }
    }
    for text in ["", "a", "\u{43f}\u{440}\u{438}", "\u{1F600}\u{1F600}"] {
        // A place that is no char boundary is inside a letter by what the function says of it (below), so only the places between chars are asked, and one past the end.
        for at in (0..=text.len()).filter(|at| text.is_char_boundary(*at)).chain([text.len() + 2]) {
            assert!(!inside_a_letter(text, at), "{text:?} has no letter of several chars: at {at}");
        }
    }
    let family = format!("{FAMILY}x");
    assert!(inside_a_letter(&family, 1), "a place that is no char boundary is inside a letter");
    let zalgo = format!("a{}", "\u{301}".repeat(1000));
    assert!(inside_a_letter(&zalgo, 1 + 2 * 500) && !inside_a_letter(&zalgo, zalgo.len()), "a thousand marks are one letter");
    let long = format!("{}{FAMILY}", "a".repeat(2_000_000));
    assert!(inside_a_letter(&long, 2_000_000 + 4) && !inside_a_letter(&long, 2_000_000), "a place in a text of millions of chars is told as quickly as one in a short text");
}
