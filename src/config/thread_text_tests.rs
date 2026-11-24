//! `thread_text`: how big the agent's words are in a Thread, apart from the window (`normal` unless the file says `small` or `large`). What the key says, that a default is not written out, that a word it
//! does not know is an error and never a quiet default, and what the Settings' pick writes. What a Thread does with it is `chat_ui/window_tests/text_size.rs`; the row is
//! `settings_ui/window_tests/thread_text_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_words_are_normal_unless_the_file_says_a_step_and_a_default_is_not_written_out() {
    assert_eq!(Config::default().thread_text(), ThreadText::Normal);
    assert_eq!(Config::default().thread_text, None, "a default is not written out");
    assert_eq!(Config::parse("").unwrap().thread_text(), ThreadText::Normal);
    for (word, step) in [("small", ThreadText::Small), ("normal", ThreadText::Normal), ("large", ThreadText::Large)] {
        assert_eq!(Config::parse(&format!("thread_text = \"{word}\"")).unwrap().thread_text(), step, "{word}");
        assert_eq!(step.word(), word, "the word that the settings write is the word that the file reads");
    }
}

#[test]
fn a_word_the_key_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["thread_text = \"huge\"", "thread_text = \"Large\"", "thread_text = 2", "thread_text = true", "thread_text = \"\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_among_the_choices_of_a_thread() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# thread_text")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "thread_text = \"normal\"\n", "one line, a comment in the template");
    assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("thread_text ")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# wrap_code") < at("# thread_text") && at("# thread_text") < at("# suggest_next"), "it stands with the Thread's own choices");
}

#[test]
fn the_pick_of_the_settings_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for step in [ThreadText::Small, ThreadText::Large, ThreadText::Normal] {
            let text = apply(start, &Pick::ThreadText(step).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().thread_text(), step, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("thread_text = ")).count(), 1, "{text}");
            let again = apply(&text, &Pick::ThreadText(ThreadText::Large).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().thread_text(), ThreadText::Large, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("thread_text = ")).count(), 1, "{again}");
        }
    }
}

#[test]
fn the_keys_beside_it_keep_their_own_words_and_the_reference_has_a_row_for_the_key() {
    let config = Config::parse("thread_text = \"large\"\nthread_width = \"wide\"\nwrap_code = true").unwrap();
    assert_eq!(config.thread_text(), ThreadText::Large);
    assert_eq!(config.thread_width(), ThreadWidth::Wide);
    assert!(config.wrap_code());
    assert!(REFERENCE.contains("| `thread_text` |"), "docs/REFERENCE.md has a row for thread_text");
}
