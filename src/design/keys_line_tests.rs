//! The line of keys: its words, its numbers, and the three places that say it.

use super::*;

/// Every act of the table, to read it as a whole.
const ACTS: [Key; 5] = [CHOOSE, TAKE, CLOSE, BACK, ADD_TO_PROMPT];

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
    // The files' picking says `back` and the lists `close`: the table's words.
    assert_eq!((BACK.word, CLOSE.word), ("back", "close"));
}

#[test]
fn every_act_of_the_table_has_its_word_in_a_russian_window() {
    assert_eq!(words(COMPLETIONS), "\u{2191}\u{2193} choose \u{b7} \u{21b5} take \u{b7} esc close");
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for act in ACTS {
        let said = tr!(act.word);
        assert_ne!(said, act.word, "`{}` has no row in the table of Russian", act.word);
        assert!(!said.chars().any(|letter| letter.is_ascii_alphabetic()), "`{}` is said `{said}`: no English letter is left", act.word);
    }
    assert_eq!(words(COMPLETIONS), "\u{2191}\u{2193} выбрать \u{b7} \u{21b5} принять \u{b7} esc закрыть");
    assert_eq!(words(FILES), "\u{2191}\u{2193} выбрать \u{b7} \u{21b5} добавить в промпт \u{b7} esc назад");
}

#[test]
fn a_sign_that_the_words_family_lacks_is_looked_for_in_the_family_a_machine_names() {
    use crate::os_fonts::{Target, key_sign_families};
    // Windows falls to Segoe UI Symbol for Enter and Tab, whose signs are a speck four points wide in a cap: it names the family that draws them at the size of the words.
    // A Mac and the rest name none, so what they draw is what they drew.
    assert_eq!(key_sign_families(Target::Windows), ["Lucida Sans Unicode"]);
    assert!(key_sign_families(Target::Mac).is_empty() && key_sign_families(Target::Other).is_empty());
    let mut windows = key_signs_from(div(), key_sign_families(Target::Windows));
    let list = windows.text_style().font_fallbacks.as_ref().map(|list| list.fallback_list().to_vec());
    assert_eq!(list, Some(vec!["Lucida Sans Unicode".to_string()]), "a cap on Windows looks for the sign in that family first");
    let mut mac = key_signs_from(div(), key_sign_families(Target::Mac));
    assert!(mac.text_style().font_fallbacks.is_none(), "a cap on a Mac is given no list: it is drawn as it was");
}

/// The places that say keys at the foot of a list, and the name of the table that each takes its words from. (The list over a Thread's field said them too until it became Cursor's
/// small popover, which has no line of keys: its keys do what they did and are told by nothing. The rail's card said them too until its foot of buttons went: Esc is a cap beside the button it
/// presses now (`rail_ui/keycaps.rs`), and the pin of its line is deleted with the line.)
const PLACES: [(&str, &str); 3] = [
    ("src/view.rs", "keys_line::COMPLETIONS"),
    ("src/workspace/files_view.rs", "keys_line::FILES"),
    ("src/palette.rs", "keys_line::CHOOSE"),
];

/// What those places said by hand before: a place that has one of these again has a line of its own.
const HAND_WRITTEN: [&str; 6] = ["Enter or Tab to take it", "Esc to leave it", "take   esc close", "pick \\u{b7}", "what: \"select\"", "\"r reply\""];

#[test]
fn the_three_strings_come_from_the_one_table() {
    let root = crate::testkit::tree::root();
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
