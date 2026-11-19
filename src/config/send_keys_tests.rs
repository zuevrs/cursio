//! `send_with` and `send_while_working`: which key sends a message from the field of a Thread, and what the key that sends does while the agent works. What the
//! keys say, that a default is not written out, that a word they do not know is an error and never a quiet default, and what the Settings' picks write. What a
//! Thread does with them is `chat_ui/window_tests/send_keys.rs`; the rows are `settings_ui/window_tests/send_keys_rows.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn return_sends_and_a_message_queues_unless_the_file_says_otherwise_and_a_default_is_not_written_out() {
    assert_eq!(Config::default().send_with(), SendWith::Return);
    assert_eq!(Config::default().send_while_working(), SendWhileWorking::Queue);
    assert_eq!((Config::default().send_with, Config::default().send_while_working), (None, None), "a default is not written out");
    let empty = Config::parse("").unwrap();
    assert_eq!((empty.send_with(), empty.send_while_working()), (SendWith::Return, SendWhileWorking::Queue));
}

#[test]
fn the_words_of_both_keys_are_read_and_come_back_as_they_were_said() {
    for (word, choice) in [("return", SendWith::Return), ("command-return", SendWith::CommandReturn)] {
        let config = Config::parse(&format!("send_with = \"{word}\"")).unwrap();
        assert_eq!(config.send_with(), choice, "{word}");
        assert_eq!(config.send_with.map(SendWith::word), Some(word), "the word comes back as it was said");
    }
    for (word, choice) in [("queue", SendWhileWorking::Queue), ("steer", SendWhileWorking::Steer)] {
        let config = Config::parse(&format!("send_while_working = \"{word}\"")).unwrap();
        assert_eq!(config.send_while_working(), choice, "{word}");
        assert_eq!(config.send_while_working.map(SendWhileWorking::word), Some(word), "the word comes back as it was said");
    }
}

#[test]
fn a_word_the_keys_do_not_know_is_an_error_and_never_a_silent_default() {
    for bad in [
        "send_with = \"enter\"",
        "send_with = \"command\"",
        "send_with = \"command_return\"",
        "send_with = true",
        "send_with = \"\"",
        "send_while_working = \"follow\"",
        "send_while_working = \"Steer\"",
        "send_while_working = 1",
        "send_while_working = \"\"",
    ] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_each_key_in_as_many_words_as_the_default_and_with_the_keys_of_the_thread() {
    for (key, default) in [("send_with", "return"), ("send_while_working", "queue")] {
        let line: String = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key}"))).map(|line| format!("{}\n", &line[2..])).collect();
        assert_eq!(line, format!("{key} = \"{default}\"\n"), "one line, a comment in the template");
        assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
        assert!(!TEMPLATE.lines().any(|line| line.starts_with(&format!("{key} "))), "nothing is written until a word is picked");
    }
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# new_page") < at("# send_with") && at("# send_with") < at("# send_while_working") && at("# send_while_working") < at("# diff_view"), "they stand with the Thread's own choices");
}

#[test]
fn the_picks_of_the_settings_write_their_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for choice in [SendWith::Return, SendWith::CommandReturn] {
            let text = apply(start, &Pick::SendWith(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().send_with(), choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("send_with = ")).count(), 1, "{text}");
            // Another pick of it again changes the one line and adds none, and the key beside it is not touched.
            let again = apply(&text, &Pick::SendWith(SendWith::CommandReturn).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().send_with(), SendWith::CommandReturn, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("send_with = ")).count(), 1, "{again}");
            assert_eq!(Config::parse(&again).unwrap().send_while_working(), SendWhileWorking::Queue, "{again}");
        }
        for choice in [SendWhileWorking::Queue, SendWhileWorking::Steer] {
            let text = apply(start, &Pick::SendWhileWorking(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().send_while_working(), choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("send_while_working = ")).count(), 1, "{text}");
            let again = apply(&text, &Pick::SendWhileWorking(SendWhileWorking::Steer).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().send_while_working(), SendWhileWorking::Steer, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("send_while_working = ")).count(), 1, "{again}");
            assert_eq!(Config::parse(&again).unwrap().send_with(), SendWith::Return, "{again}");
        }
    }
}

#[test]
fn the_keys_beside_them_keep_their_own_words() {
    let config = Config::parse("new_page = false\nsend_with = \"command-return\"\nthread_calls = \"every\"\nsend_while_working = \"steer\"").unwrap();
    assert!(!config.new_page());
    assert_eq!((config.send_with(), config.send_while_working()), (SendWith::CommandReturn, SendWhileWorking::Steer));
    assert_eq!(config.thread_calls(), ThreadCalls::Every);
}
