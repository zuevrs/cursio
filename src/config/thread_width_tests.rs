//! `thread_width` and `wrap_code`: how wide the column of a Thread is at most, and whether the long lines of code, of a diff and of what a command printed wrap. What the keys say,
//! that a default is not written out, that a word they do not know is an error and never a quiet default, and what the Settings' picks write. What a Thread does with them is
//! `chat_ui/window_tests/column_look.rs`; the rows are `settings_ui/window_tests/column_look_rows.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn the_column_is_the_one_it_always_was_and_lines_do_not_wrap_unless_the_file_says_otherwise_and_a_default_is_not_written_out() {
    assert_eq!(Config::default().thread_width(), ThreadWidth::Normal);
    assert!(!Config::default().wrap_code());
    assert_eq!((Config::default().thread_width, Config::default().wrap_code), (None, None), "a default is not written out");
    let empty = Config::parse("").unwrap();
    assert_eq!((empty.thread_width(), empty.wrap_code()), (ThreadWidth::Normal, false));
}

#[test]
fn the_steps_of_the_width_and_both_words_of_the_wrap_are_read_and_come_back_as_they_were_said() {
    for (word, choice) in [("narrow", ThreadWidth::Narrow), ("normal", ThreadWidth::Normal), ("wide", ThreadWidth::Wide)] {
        let config = Config::parse(&format!("thread_width = \"{word}\"")).unwrap();
        assert_eq!(config.thread_width(), choice, "{word}");
        assert_eq!(config.thread_width.map(ThreadWidth::word), Some(word), "the word comes back as it was said");
    }
    assert!(Config::parse("wrap_code = true").unwrap().wrap_code());
    assert!(!Config::parse("wrap_code = false").unwrap().wrap_code());
}

#[test]
fn a_word_the_keys_do_not_know_is_an_error_and_never_a_silent_default() {
    for bad in [
        "thread_width = \"medium\"",
        "thread_width = \"Wide\"",
        "thread_width = \"780\"",
        "thread_width = 780",
        "thread_width = true",
        "thread_width = \"\"",
        "wrap_code = \"yes\"",
        "wrap_code = 1",
        "wrap_code = \"\"",
    ] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_each_key_in_as_many_words_as_the_default_and_after_the_keys_of_the_field() {
    for (key, default) in [("thread_width", "\"normal\""), ("wrap_code", "false")] {
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key}"))).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line, format!("{key} = {default}\n"), "one line, a comment in the template");
        assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(&format!("{key} "))), "nothing is written until a word is picked");
    }
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# send_while_working") < at("# thread_width") && at("# thread_width") < at("# wrap_code") && at("# wrap_code") < at("# diff_view"), "they stand with the Thread's own choices");
}

#[test]
fn the_picks_of_the_settings_write_their_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for choice in [ThreadWidth::Narrow, ThreadWidth::Normal, ThreadWidth::Wide] {
            let text = apply(start, &Pick::ThreadWidth(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().thread_width(), choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("thread_width = ")).count(), 1, "{text}");
            // Another pick of it again changes the one line and adds none, and the key beside it is not touched.
            let again = apply(&text, &Pick::ThreadWidth(ThreadWidth::Wide).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().thread_width(), ThreadWidth::Wide, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("thread_width = ")).count(), 1, "{again}");
            assert!(!Config::parse(&again).unwrap().wrap_code(), "{again}");
        }
        for on in [true, false] {
            let text = apply(start, &Pick::WrapCode(on).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().wrap_code(), on, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("wrap_code = ")).count(), 1, "{text}");
            let again = apply(&text, &Pick::WrapCode(true).changes()).unwrap();
            assert!(Config::parse(&again).unwrap().wrap_code(), "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("wrap_code = ")).count(), 1, "{again}");
            assert_eq!(Config::parse(&again).unwrap().thread_width(), ThreadWidth::Normal, "{again}");
        }
    }
}

#[test]
fn the_keys_beside_them_keep_their_own_words() {
    let config = Config::parse("send_with = \"command-return\"\nthread_width = \"wide\"\nnew_page = false\nwrap_code = true").unwrap();
    assert_eq!((config.thread_width(), config.wrap_code()), (ThreadWidth::Wide, true));
    assert_eq!(config.send_with(), SendWith::CommandReturn);
    assert!(!config.new_page());
}
