//! What the mouse selected, made of whole letters (`whole_selection`). The editing library takes the offset of a press or a drag from a place on the screen, and a letter that is drawn in several pieces (an
//! accent that has a glyph of its own, a family of emoji the font has no picture of) gives it places inside the letter. What the logic owes is that an end inside a letter goes out to the edge of it that is
//! away from the rest, that a caret inside a letter goes to where it begins, that nothing that stands between two letters is touched, and that what comes back never cuts a letter.

use super::*;
use crate::graphemes::is_edge;
use crate::testkit::hostile;

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const FLAG: &str = "\u{1F1F7}\u{1F1FA}";
const THUMB: &str = "\u{1F44D}\u{1F3FD}";
const ACCENTED: &str = "e\u{301}";
const HANGUL: &str = "\u{1112}\u{1161}\u{11AB}";
const LETTERS: [&str; 5] = [FAMILY, FLAG, THUMB, ACCENTED, HANGUL];

/// The places between the chars of `letter`, which is at `start..end` of a text: where a drag can end and no letter ends.
fn inside(text: &str, letter: &Range<usize>) -> Vec<usize> {
    (letter.start + 1..letter.end).filter(|at| text.is_char_boundary(*at)).collect()
}

#[test]
fn an_end_inside_a_letter_goes_out_to_the_edge_of_it_that_is_away_from_the_rest() {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let whole = 2..2 + letter.len();
        for at in inside(&text, &whole) {
            // A drag to the right that ends inside the letter takes the letter.
            assert_eq!(whole_selection(&text, &(0..at)), Some(0..whole.end), "{letter:?}: 0..{at}");
            // A drag to the left that ends inside it, which is a selection that begins there.
            assert_eq!(whole_selection(&text, &(at..text.len())), Some(whole.start..text.len()), "{letter:?}: {at}..");
            // Both ends inside the one letter: the letter, whole.
            for other in inside(&text, &whole).into_iter().filter(|other| *other > at) {
                assert_eq!(whole_selection(&text, &(at..other)), Some(whole.clone()), "{letter:?}: {at}..{other}");
            }
        }
    }
}

#[test]
fn a_caret_inside_a_letter_goes_to_where_the_letter_begins() {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let whole = 2..2 + letter.len();
        for at in inside(&text, &whole) {
            assert_eq!(whole_selection(&text, &(at..at)), Some(whole.start..whole.start), "{letter:?}: {at}");
        }
    }
}

#[test]
fn what_stands_between_two_letters_is_left_as_it_is() {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let whole = 2..2 + letter.len();
        for selected in [0..0, 1..1, whole.start..whole.start, whole.end..whole.end, text.len()..text.len(), 0..text.len(), 0..whole.start, whole.start..whole.end, whole.end..text.len(), 1..whole.end + 1] {
            assert_eq!(whole_selection(&text, &selected), None, "{letter:?}: {selected:?}");
        }
    }
    for text in ["", "a", "abc", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}", "caf\u{e9}", "\u{65e5}\u{672c}\u{8a9e}", "line\nline", "\u{1F600}x"] {
        let edges: Vec<usize> = (0..=text.len()).filter(|at| text.is_char_boundary(*at)).collect();
        for &from in &edges {
            for &to in edges.iter().filter(|to| **to >= from) {
                assert_eq!(whole_selection(text, &(from..to)), None, "{text:?}: {from}..{to}");
            }
        }
    }
}

#[test]
fn two_letters_side_by_side_are_two_and_a_selection_that_ends_between_them_is_whole() {
    let text = format!("{FLAG}\u{1F1FA}\u{1F1F8}{FAMILY}");
    let (first, second) = (0..FLAG.len(), FLAG.len()..2 * FLAG.len());
    assert_eq!(whole_selection(&text, &(0..first.end)), None, "the first flag is selected whole");
    assert_eq!(whole_selection(&text, &(0..second.start + 4)), Some(0..second.end), "a drag that ends in the second flag takes it, and not the family after it");
    assert_eq!(whole_selection(&text, &(first.start + 4..second.end)), Some(0..second.end), "one that begins in the first takes it, and not what is before it");
    assert_eq!(whole_selection(&text, &(first.start + 4..second.start + 4)), Some(0..second.end), "both ends inside, one in each");
}

#[test]
fn a_selection_in_a_text_of_millions_of_chars_and_one_with_a_thousand_marks_is_widened_where_it_ends() {
    let long = format!("{}{FAMILY}{}", "a".repeat(2_000_000), "b".repeat(2_000_000));
    let family = 2_000_000..2_000_000 + FAMILY.len();
    assert_eq!(whole_selection(&long, &(0..family.start + 4)), Some(0..family.end));
    assert_eq!(whole_selection(&long, &(family.start + 4..long.len())), Some(family.start..long.len()));
    let zalgo = format!("a{}", "\u{301}".repeat(1000));
    assert_eq!(whole_selection(&zalgo, &(0..1 + 2 * 500)), Some(0..zalgo.len()), "a base letter with a thousand marks is one letter");
    assert_eq!(whole_selection(&zalgo, &(1 + 2 * 500..1 + 2 * 500)), Some(0..0));
}

#[test]
fn a_place_that_is_past_the_end_or_in_no_char_is_never_a_panic() {
    let text = format!("a{FAMILY}b");
    for from in 0..=text.len() + 4 {
        for to in from..=text.len() + 4 {
            let Some(whole) = whole_selection(&text, &(from..to)) else { continue };
            assert!(whole.start <= whole.end && whole.start <= from, "{from}..{to} came back as {whole:?}");
            if to <= text.len() {
                assert!(text.is_char_boundary(whole.start) && text.is_char_boundary(whole.end), "{from}..{to} came back inside a char: {whole:?}");
            } else {
                assert_eq!(whole.end, to, "{from}..{to}: a place past the end is left where it is");
            }
        }
    }
}

#[test]
fn whatever_the_text_the_selection_that_comes_back_covers_the_one_that_was_made_and_cuts_no_letter() {
    let mut texts: Vec<String> = hostile::texts().into_iter().map(|(_, text)| text).collect();
    texts.extend(LETTERS.iter().map(|letter| format!("x{letter}y{letter}{letter}")));
    for text in texts {
        // Every place between two chars is tried as an end, as far as a text of a few hundred chars lets it be (a longer one is sampled).
        let places: Vec<usize> = (0..=text.len()).filter(|at| text.is_char_boundary(*at)).step_by(1 + text.len() / 300).collect();
        for &from in &places {
            for &to in places.iter().filter(|to| **to >= from).step_by(7) {
                let selected = from..to;
                match whole_selection(&text, &selected) {
                    None => assert!(is_edge(&text, from) && is_edge(&text, to), "{text:?}: {selected:?} was left and an end of it cuts a letter"),
                    Some(whole) => {
                        if selected.is_empty() {
                            assert!(whole.is_empty() && whole.start <= selected.start, "{text:?}: a caret at {from} came back as {whole:?}");
                        } else {
                            assert!(whole.start <= selected.start && whole.end >= selected.end, "{text:?}: {selected:?} is not covered by {whole:?}");
                        }
                        assert!(is_edge(&text, whole.start) && is_edge(&text, whole.end), "{text:?}: {selected:?} came back as {whole:?}, which cuts a letter");
                    }
                }
            }
        }
    }
}
