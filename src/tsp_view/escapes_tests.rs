//! The text of an `ansi` node is read by the one grammar of escape sequences (`escapes`): a hostile line keeps its words, the colours become runs, and every other
//! sequence goes whole, where the older reader dropped only the `ESC` and printed the rest (`ESC ( B` printed its `B`, `ESC [ ? 25 h` printed `25h`). A title (`ESC ] ... BEL`)
//! keeps its words, as the pin in `tests` has it.

use super::*;
use crate::testkit::escapes::corpus;
use crate::theme::Appearance;

fn read(line: &str) -> (String, usize) {
    let (text, runs) = ansi_line(line, &Theme::new(Appearance::Dark));
    (text, runs.len())
}

#[test]
fn a_hostile_line_keeps_its_words_and_loses_every_sequence_that_is_no_colour_whole() {
    for (text, words) in corpus::HOSTILE {
        assert_eq!(read(text).0, *words, "{text:?}");
    }
}

#[test]
fn the_words_of_a_title_stay_and_what_ends_it_goes() {
    for (text, words) in [
        ("a\u{1b}]0;title\u{7}b", "a]0;titleb"),
        ("a\u{1b}]0;title\u{1b}\\b", "a]0;titleb"),
        ("a\u{1b}]0;title\u{9c}b", "a]0;titleb"),
        ("a\u{1b}]0;never ends", "a]0;never ends"),
        // The other introducer of a string is no title: it goes whole.
        ("a\u{9d}0;title\u{7}b", "ab"),
        // A title that is cut by another sequence ends there, and the colour that follows it is read as a colour.
        ("a\u{1b}]0;ti\u{1b}[31mb", "a]0;tib"),
    ] {
        assert_eq!(read(text).0, words, "{text:?}");
    }
    assert_eq!(read("a\u{1b}]0;ti\u{1b}[31mb").1, 1);
}

#[test]
fn a_colour_becomes_a_run_and_a_sequence_that_only_looks_like_one_does_not() {
    assert_eq!(read("\u{1b}(B\u{1b}[31mred\u{1b}[0m and \u{1b}[1mbold\u{1b}[m"), ("red and bold".to_string(), 2));
    for (text, words) in [("\u{1b}[?1mx", "x"), ("\u{1b}[31 mx", "x"), ("\u{1b}[>4;2mx", "x"), ("\u{9b}31mx", "x"), ("x\u{1b}[31", "x")] {
        assert_eq!(read(text), (words.to_string(), 0), "{text:?}");
    }
}

#[test]
fn a_tab_is_four_blanks_and_a_control_is_dropped_as_before() {
    assert_eq!(read("a\tb\u{7}c").0, "a    bc");
}
