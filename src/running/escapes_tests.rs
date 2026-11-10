//! A line of a command's output is read by the one grammar of escape sequences (`escapes`): a hostile line keeps its words and loses every sequence whole,
//! where the older reader ended each by a guess and left the rest on the screen (`ESC ( B` printed its `B`, the body of a device control string was printed as words).

use super::plain;
use crate::escapes::corpus;

#[test]
fn a_hostile_line_keeps_its_words_and_loses_every_sequence_whole() {
    for (text, words) in corpus::HOSTILE {
        assert_eq!(plain(text), *words, "{text:?}");
    }
}

#[test]
fn a_string_that_has_no_end_takes_no_more_than_its_line_and_one_that_ends_gives_the_words_after_it_back() {
    for (text, words) in [
        ("a\u{1b}]0;title\u{7}b", "ab"),
        ("a\u{1b}]0;title\u{1b}\\b", "ab"),
        ("a\u{1b}]0;title\u{9c}b", "ab"),
        ("a\u{1b}]0;never ends", "a"),
        ("a\u{9d}0;title\u{7}b", "ab"),
        // A string that is cut by the beginning of another sequence ends there, and the other is read in its turn.
        ("a\u{1b}]0;ti\u{1b}[31mb", "ab"),
        ("x\u{1b}]0;never ends\ny", "xy"),
    ] {
        assert_eq!(plain(text), words, "{text:?}");
    }
    for text in corpus::STRINGS {
        assert!(!plain(text).contains("title"), "{text:?}");
    }
}

#[test]
fn what_is_left_is_still_made_of_blanks_and_letters_a_tab_is_a_space_and_a_control_is_dropped() {
    assert_eq!(plain("a\tb\u{7}c\r"), "a bc");
    assert_eq!(plain("\u{1b}[1mbold\u{1b}[0m and \u{1b}[38;2;1;2;3mrgb\u{1b}[m"), "bold and rgb");
}
