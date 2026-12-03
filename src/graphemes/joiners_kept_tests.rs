//! `without_unseen_keeping_joiners`: what a name is made of after the marks that are not for the eye are gone. A joiner between two letters or two emoji holds them (a family is one picture, the half-space of a
//! Persian word keeps its two parts apart without a blank), so it stays; a joiner with no letter or emoji on a side joins nothing and goes with the marks that turn a line round or hide a stretch.

use super::*;
use crate::testkit::hostile;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
/// "mykhaham" ("I want"), as Persian writes it: the verb prefix and its stem with a half-space between them.
const PERSIAN: &str = "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}";
/// "shri" in Sinhala: the joiner follows the virama of the first letter and the second letter hangs under it.
const SINHALA: &str = "\u{dc1}\u{dca}\u{200d}\u{dbb}\u{dd2}";

fn kept(text: &str) -> String {
    without_unseen_keeping_joiners(text)
}

#[test]
fn a_joiner_between_two_emoji_or_two_letters_stays_so_that_the_family_is_one_picture_and_the_word_is_one_word() {
    for text in [FAMILY, PERSIAN, SINHALA, "\u{1F469}\u{1F3FD}\u{200d}\u{1F4BB}", "\u{2764}\u{fe0f}\u{200d}\u{1F525}", "fix \u{1F468}\u{200d}\u{1F469} login"] {
        assert_eq!(kept(text), text, "{text:?}");
    }
    assert_eq!(kept(FAMILY).graphemes(true).count(), 1, "the family is one picture still");
}

#[test]
fn a_joiner_with_no_letter_or_emoji_on_a_side_goes() {
    let cases = [
        ("\u{200d}a", "a", "at the start"),
        ("a\u{200d}", "a", "at the end"),
        ("a \u{200d}b", "a b", "after a blank"),
        ("a\u{200d} b", "a b", "before a blank"),
        ("a\u{200d}\nb", "a\nb", "before a line break"),
        ("1\u{200d}2", "12", "between digits"),
        ("-\u{200c}-", "--", "between marks of punctuation"),
        ("\u{200c}", "", "alone"),
        (" \u{200d} ", "  ", "between blanks"),
        ("\u{1F468}\u{200d}", "\u{1F468}", "after an emoji and before nothing"),
        ("a\u{200d}\u{200b}b", "ab", "before a mark that is no joiner"),
    ];
    for (text, left, why) in cases {
        assert_eq!(kept(text), left, "{why}: {text:?}");
    }
    // Two in a row hold one thing together: one is enough.
    assert_eq!(kept("a\u{200d}\u{200d}b"), "a\u{200d}b");
    assert_eq!(kept("a\u{200c}\u{200d}b"), "a\u{200d}b");
}

#[test]
fn the_other_marks_that_are_not_for_the_eye_still_go_wherever_they_stand() {
    for ch in (0..=0x10ffff_u32).filter_map(char::from_u32).filter(|ch| is_unseen(*ch) && !is_joiner(*ch)) {
        assert_eq!(kept(&format!("a{ch}b")), "ab", "{ch:?} between letters");
        assert_eq!(kept(&format!("\u{1F468}{ch}\u{200d}\u{1F469}")), "\u{1F468}\u{200d}\u{1F469}", "{ch:?} in a family goes, the joiner stays");
        assert_eq!(kept(&format!("{ch}")), "", "{ch:?} alone");
    }
    // The ones that turn the text round are in it.
    assert_eq!(kept("abc\u{202e}def\u{200f}ghi"), "abcdefghi");
}

#[test]
fn what_is_said_is_the_same_text_said_again_and_has_no_mark_but_a_joiner_with_a_letter_or_an_emoji_on_each_side() {
    hostile::each_cut(0, |text, _| {
        let said = kept(text);
        assert_eq!(kept(&said), said, "{text:?}: said twice is said once");
        let marks: Vec<char> = said.chars().filter(|ch| is_unseen(*ch)).collect();
        assert!(marks.iter().all(|ch| is_joiner(*ch)), "{text:?}: {marks:?}");
        // Each joiner that is left has a letter or an emoji before it, at the head of its cluster, and one after it.
        for (at, ch) in said.char_indices().filter(|(_, ch)| is_joiner(*ch)) {
            let before = said[..at].graphemes(true).next_back().and_then(|cluster| cluster.chars().next());
            let after = said[at + ch.len_utf8()..].chars().next();
            assert!(before.is_some_and(carries) && after.is_some_and(carries), "{text:?} -> {said:?}: the joiner at {at}");
        }
        // Nothing but marks was taken out.
        let plain: String = text.chars().filter(|ch| !is_unseen(*ch)).collect();
        assert_eq!(said.chars().filter(|ch| !is_joiner(*ch)).collect::<String>(), plain.chars().filter(|ch| !is_joiner(*ch)).collect::<String>(), "{text:?}");
    });
}

#[test]
fn a_chain_of_joined_emoji_as_long_as_a_hostile_name_can_be_is_cleaned_in_one_pass() {
    // One cluster of two hundred thousand emoji with a joiner between each pair: asking for the whole cluster at each joiner would be a pass over it for each of them.
    let chain = format!("{}\u{1F468}", "\u{1F468}\u{200d}".repeat(200_000));
    let said = crate::testkit::mutate::within_cpu("a chain of two hundred thousand joined emoji", 2, || kept(&chain));
    assert_eq!(said, chain, "each joiner of the chain has an emoji on each side");
}
