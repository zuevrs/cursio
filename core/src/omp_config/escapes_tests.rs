//! `omp config list` is read by the one grammar of escape sequences (`escapes`) when the agent colours it in spite of `NO_COLOR`: a hostile line keeps its words
//! and loses every sequence whole (the older reader knew the control sequence only, so `ESC ( B`, a string and a one-character introducer left their bytes in a key or a value).

use super::strip_ansi;
use crate::escapes::corpus;

#[test]
fn a_hostile_line_keeps_its_words_and_loses_every_sequence_whole() {
    for (text, words) in corpus::HOSTILE {
        assert_eq!(strip_ansi(text), *words, "{text:?}");
    }
    for text in corpus::STRINGS {
        assert!(!strip_ansi(text).contains("title") && !strip_ansi(text).contains('\u{1b}'), "{text:?}");
    }
}

#[test]
fn a_line_that_is_coloured_by_the_agent_is_read_as_the_plain_one() {
    assert_eq!(strip_ansi("\u{1b}[1mthinking\u{1b}[0m = \u{1b}[32mhigh\u{1b}(B\u{1b}[m"), "thinking = high");
    // Only sequences go: the person's tab and a bell are left for the parser to treat as it did.
    assert_eq!(strip_ansi("a\tb\u{7}"), "a\tb\u{7}");
}
