//! `suggest_next`: whether the empty field of a Thread offers the grey prediction of the next message (on unless the file says `false`). What the key says, that a default is not written out,
//! that a word it does not know is an error and never a quiet default, and what the Settings' pick writes. What a Thread does with it is `chat_ui/window_tests/suggest_switch.rs`; the row is
//! `settings_ui/window_tests/suggest_next_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_prediction_is_on_unless_the_file_says_it_is_off_and_a_default_is_not_written_out() {
    assert!(Config::default().suggest_next());
    assert_eq!(Config::default().suggest_next, None, "a default is not written out");
    assert!(Config::parse("").unwrap().suggest_next());
    assert!(Config::parse("suggest_next = true").unwrap().suggest_next());
    assert!(!Config::parse("suggest_next = false").unwrap().suggest_next());
}

#[test]
fn a_word_the_key_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["suggest_next = \"yes\"", "suggest_next = 1", "suggest_next = \"\"", "suggest_next = \"off\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_among_the_choices_of_a_thread() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# suggest_next")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "suggest_next = true\n", "one line, a comment in the template");
    assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("suggest_next ")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# wrap_code") < at("# suggest_next") && at("# suggest_next") < at("# diff_view"), "it stands with the Thread's own choices");
}

#[test]
fn the_pick_of_the_settings_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for on in [true, false] {
            let text = apply(start, &Pick::SuggestNext(on).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().suggest_next(), on, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("suggest_next = ")).count(), 1, "{text}");
            // Another pick of it again changes the one line and adds none.
            let again = apply(&text, &Pick::SuggestNext(!on).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().suggest_next(), !on, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("suggest_next = ")).count(), 1, "{again}");
        }
    }
}

#[test]
fn the_key_beside_it_keeps_its_own_word_and_the_reference_has_a_row_for_the_key() {
    let config = Config::parse("suggest_next = false\nwrap_code = true").unwrap();
    assert!(!config.suggest_next());
    assert!(config.wrap_code());
    assert!(REFERENCE.contains("| `suggest_next` |"), "docs/REFERENCE.md has a row for suggest_next");
}
