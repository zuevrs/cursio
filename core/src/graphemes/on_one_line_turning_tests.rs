//! `on_one_line`: the name of a file as a row of a list draws it. A character that turns a line round is left out of it (the file may have come in with a download or from an agent), and
//! what only looks like one (a joiner, a mark of direction, a letter with its accent) is part of the name and stays.

use super::*;
use std::borrow::Cow;

/// The nine of "Trojan Source" (`wire::is_turning`): the embeddings, the overrides, the isolates and their ends.
const TURNING: [char; 9] = ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

#[test]
fn a_name_is_drawn_without_the_characters_that_turn_a_line_round() {
    for turning in TURNING {
        let cases = [
            (format!("invoice{turning}fdp.exe"), "invoicefdp.exe"),
            (format!("{turning}\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}{turning}.txt"), "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}.txt"),
            (format!("a{turning}\nb"), "a\u{23ce}b"),
            (format!("{turning}"), ""),
        ];
        for (name, drawn) in cases {
            assert_eq!(on_one_line(&name), drawn, "{turning:?} in {name:?}");
        }
    }
}

#[test]
fn what_is_no_one_of_the_nine_stays_in_a_name_and_the_name_is_not_copied() {
    // A joiner holds the emoji of a family and the half-space of a Persian word together, a mark of direction is a letter's own, and an accent apart from its letter is the name of a file made on a Mac.
    for name in ["\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}.txt", "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}.txt", "a\u{200f}b\u{200e}c.txt", "\u{438}\u{306}.txt"] {
        assert!(matches!(on_one_line(name), Cow::Borrowed(_)), "{name:?} is not copied");
    }
}

#[test]
fn nothing_of_the_hostile_texts_is_left_that_moves_or_turns_a_line() {
    for (label, text) in crate::testkit::hostile::texts() {
        let drawn = on_one_line(&text);
        assert!(!drawn.chars().any(|ch| ch.is_control() || crate::wire::is_turning(ch)), "{label}: {drawn:?}");
    }
}
