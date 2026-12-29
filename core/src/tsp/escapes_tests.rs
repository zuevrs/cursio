//! The screen of an agent is cut into letters and colours by the one grammar of escape sequences (`escapes`): a hostile line keeps its words, the colours stay,
//! and every other sequence goes whole, where the older reader ended each by a guess (a colour with more than 64 numbers was cut and its tail printed, and `ESC ( B` printed its `B`).

use super::*;
use crate::escapes::corpus;

fn shown(tokens: &[Tok]) -> String {
    tokens.iter().filter_map(|tok| if let Tok::Ch(ch) = tok { Some(*ch) } else { None }).collect()
}

fn colours(tokens: &[Tok]) -> Vec<&str> {
    tokens.iter().filter_map(|tok| if let Tok::Sgr(sequence) = tok { Some(sequence.as_str()) } else { None }).collect()
}

#[test]
fn a_hostile_line_keeps_its_words_and_loses_every_sequence_that_is_no_colour_whole() {
    for (text, words) in corpus::HOSTILE {
        assert_eq!(shown(&tokens(text)), *words, "{text:?}");
    }
}

#[test]
fn a_string_is_let_go_whole_where_it_ends_or_where_its_line_does_and_a_colour_that_follows_it_stays() {
    for text in corpus::STRINGS {
        let got = tokens(text);
        assert!(!shown(&got).contains("title") && !shown(&got).contains(']'), "{text:?}");
    }
    let got = tokens("a\u{1b}]0;ti\u{1b}[31mb");
    assert_eq!((shown(&got), colours(&got)), ("ab".to_string(), vec!["\u{1b}[31m"]));
    assert_eq!(shown(&tokens("x\u{1b}]0;never ends\ny")), "xy");
}

#[test]
fn a_colour_stays_whole_a_cut_or_a_long_one_does_not_and_nothing_of_it_is_printed() {
    let got = tokens("\u{1b}[1;31mred\u{1b}[0m\u{1b}[m \u{1b}[38:2::1:2:3mx");
    assert_eq!(shown(&got), "red x");
    assert_eq!(colours(&got), ["\u{1b}[1;31m", "\u{1b}[0m", "\u{1b}[m", "\u{1b}[38:2::1:2:3m"]);
    for long in [format!("a\u{1b}[{}mb", "1;".repeat(50)), format!("a\u{1b}[{}mb", "7".repeat(5000))] {
        let got = tokens(&long);
        assert_eq!((shown(&got), colours(&got).len()), ("ab".to_string(), 0), "{} bytes", long.len());
    }
    let cut = tokens("a\u{1b}[31");
    assert_eq!((shown(&cut), colours(&cut).len()), ("a".to_string(), 0));
}

#[test]
fn a_tab_is_four_blanks_and_a_control_is_dropped_as_before() {
    assert_eq!(shown(&tokens("a\tb\u{7}c\u{e000}")), "a    bc");
}
