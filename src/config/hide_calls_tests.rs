//! `hide_calls`: which calls of a turn a Thread leaves out of its rows. What the key says, that a default is not written out, that a word it does not know is an error and
//! never a quiet default, and what the Settings' pick writes. What a Thread does with it is `chat_ui/tests/calls_hidden.rs` (the rows) and
//! `chat_ui/window_tests/calls_hidden.rs` (a window); the row is `settings_ui/window_tests/hide_calls_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const ALL_WORDS: [(&str, HideCalls); 4] = [("none", HideCalls::Nothing), ("worked", HideCalls::Worked), ("all", HideCalls::All), ("answers", HideCalls::Answers)];

#[test]
fn every_call_has_its_row_unless_the_file_says_otherwise_and_a_default_is_not_written_out() {
    assert_eq!(Config::default().hide_calls(), HideCalls::Nothing);
    assert_eq!(Config::default().hide_calls, None, "a default is not written out");
    assert_eq!(Config::parse("").unwrap().hide_calls(), HideCalls::Nothing);
    assert_eq!(HideCalls::default(), HideCalls::Nothing);
}

#[test]
fn the_words_are_read_and_come_back_as_they_were_said() {
    for (word, choice) in ALL_WORDS {
        let config = Config::parse(&format!("hide_calls = \"{word}\"")).unwrap();
        assert_eq!(config.hide_calls(), choice, "{word}");
        assert_eq!(config.hide_calls.map(HideCalls::word), Some(word), "the word comes back as it was said");
    }
}

#[test]
fn a_word_it_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["hide_calls = \"nothing\"", "hide_calls = \"failed\"", "hide_calls = \"Worked\"", "hide_calls = \"answers-only\"", "hide_calls = true", "hide_calls = \"\"", "hide_calls = 2"] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_and_beside_the_choice_of_how_calls_are_set() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# hide_calls")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "hide_calls = \"none\"\n", "one line, a comment in the template");
    assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("hide_calls ")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# thread_calls") < at("# hide_calls") && at("# hide_calls") < at("# new_page"), "it stands with the Thread's own choices, after how calls are set");
}

#[test]
fn the_pick_of_the_settings_writes_the_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for (_, choice) in ALL_WORDS {
            let text = apply(start, &Pick::HideCalls(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().hide_calls(), choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("hide_calls = ")).count(), 1, "{text}");
            // Another pick of it again changes the one line and adds none, and the key beside it is not touched.
            let again = apply(&text, &Pick::HideCalls(HideCalls::All).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().hide_calls(), HideCalls::All, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("hide_calls = ")).count(), 1, "{again}");
        }
    }
}

#[test]
fn the_keys_beside_it_keep_their_own_words() {
    let config = Config::parse("show_thoughts = false\nhide_calls = \"worked\"\nthread_calls = \"every\"").unwrap();
    assert!(!config.show_thoughts());
    assert_eq!(config.hide_calls(), HideCalls::Worked);
    assert_eq!(config.thread_calls(), ThreadCalls::Every);
}
