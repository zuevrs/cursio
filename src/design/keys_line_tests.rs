//! The line of keys: its words, its numbers, and the five places that say it.

use super::*;
use std::path::Path;

#[test]
fn an_act_is_its_key_then_its_word_and_the_acts_are_parted_by_a_point() {
    assert_eq!(words(&[CHOOSE, TAKE, CLOSE]), "\u{2191}\u{2193} choose \u{b7} \u{21b5} take \u{b7} esc close");
    assert_eq!(words(&[REPLY]), "r reply");
    assert_eq!(words(&[]), "");
}

#[test]
fn each_list_says_its_keys_from_the_one_table() {
    assert_eq!(words(COMPLETIONS), "\u{2191}\u{2193} choose \u{b7} \u{21b5} take \u{b7} esc close");
    assert_eq!(words(OFFERS), "\u{2191}\u{2193} choose \u{b7} \u{21b5} \u{21e5} take \u{b7} esc close");
    assert_eq!(words(FILES), "\u{2191}\u{2193} choose \u{b7} \u{21b5} add to prompt \u{b7} esc back");
}

/// Every act of the table, to read it as a whole.
const ACTS: [Key; 14] = [CHOOSE, TAKE, TAKE_WITH_TAB, CLOSE, BACK, ADD_TO_PROMPT, REPLY, SEEN, TAKE_BACK, DISMISS, YES_NO, ANSWER_ONE, TYPE_IT, OPTIONS];

#[test]
fn one_act_has_one_word_and_it_is_not_one_of_the_old_ones() {
    let acts = ACTS;
    // The words that were said in other ways before are not in the table: an act of the table is said as `choose`, `take` or `close`, never as one of these.
    for old in ["pick", "select", "to choose", "to take it", "to leave it", "take it", "leave it", "Enter", "Esc"] {
        assert!(acts.iter().all(|act| act.word != old), "`{old}` is an old word for an act, the table has `choose`, `take`, `close`: {acts:?}");
    }
    // Every word is lower case and short: it is read at a glance, between two points.
    for act in &acts {
        assert_eq!(act.word, act.word.to_lowercase());
        assert!(act.word.chars().count() <= 14, "`{}` is not a word to read at a glance", act.word);
    }
    // The acts that the rail's card and the files' picking share with the lists are the same words: `back` and `close` are the table's.
    assert_eq!((OPTIONS.word, BACK.word), ("back", "back"));
    assert_eq!(answer_among(4), "1\u{2013}4 answer");
    assert_eq!(answer_among(30), "1\u{2013}9 answer", "a number has one key: no more than nine");
}

#[test]
fn the_line_is_eleven_on_fourteen_with_six_over_and_under_and_twelve_at_the_sides() {
    assert_eq!((SIZE, LINE, PAD_Y, PAD_X), (11.0, 14.0, 6.0, 12.0));
    assert_eq!(HEIGHT, 1.0 + 6.0 + 14.0 + 6.0, "the hairline and the words with their room");
}

/// The places that say keys at the foot of a list, and the name of the table that each takes its words from.
const PLACES: [(&str, &str); 5] = [
    ("src/view.rs", "keys_line::COMPLETIONS"),
    ("src/chat_ui/view_offers.rs", "keys_line::OFFERS"),
    ("src/workspace/files_view.rs", "keys_line::FILES"),
    ("src/palette.rs", "keys_line::CHOOSE"),
    ("src/rail_ui.rs", "keys_line::REPLY"),
];

/// What those places said by hand before: a place that has one of these again has a line of its own.
const HAND_WRITTEN: [&str; 6] = ["Enter or Tab to take it", "Esc to leave it", "take   esc close", "pick \\u{b7}", "what: \"select\"", "\"r reply\""];

#[test]
fn the_five_strings_come_from_the_one_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (file, name) in PLACES {
        let source = std::fs::read_to_string(root.join(file)).unwrap_or_else(|why| panic!("{file}: {why}"));
        // The tests of a file are kept out of the reading: they pin what the line says, in the words of the table. (A file may declare test files near its
        // top, so the cut is the module of tests that is written in the file, where there is one.)
        let code = source.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or("");
        assert!(code.contains(name), "`{file}` does not take its words from `{name}`");
        for old in HAND_WRITTEN {
            assert!(!code.contains(old), "`{file}` says `{old}` by hand: its keys come from `design::keys_line`");
        }
    }
}
