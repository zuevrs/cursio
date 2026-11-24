//! `queue_send_now`: what `Send now` on a message that waits does while the agent works. What the key says, that a default is not written out, that a word it does
//! not know is an error and never a quiet default, and what the Settings' pick writes. What a Thread does with it is `chat_ui/window_tests/queue_send_now.rs` and
//! `acp/tests/send_now_stopping.rs`; the row is `settings_ui/window_tests/queue_send_now_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn send_now_stops_the_turn_unless_the_file_says_steer_and_a_default_is_not_written_out() {
    assert_eq!(Config::default().queue_send_now(), QueueSendNow::Interrupt);
    assert_eq!(Config::default().queue_send_now, None, "a default is not written out");
    assert_eq!(Config::parse("").unwrap().queue_send_now(), QueueSendNow::Interrupt);
}

#[test]
fn its_words_are_read_and_come_back_as_they_were_said() {
    for (word, choice) in [("interrupt", QueueSendNow::Interrupt), ("steer", QueueSendNow::Steer)] {
        let config = Config::parse(&format!("queue_send_now = \"{word}\"")).unwrap();
        assert_eq!(config.queue_send_now(), choice, "{word}");
        assert_eq!(config.queue_send_now.map(QueueSendNow::word), Some(word), "the word comes back as it was said");
    }
}

#[test]
fn a_word_it_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["queue_send_now = \"stop\"", "queue_send_now = \"Interrupt\"", "queue_send_now = \"queue\"", "queue_send_now = 1", "queue_send_now = true", "queue_send_now = \"\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_beside_the_keys_of_the_field() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# queue_send_now")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "queue_send_now = \"interrupt\"\n", "one line, a comment in the template");
    assert!(Config::parse(&line).is_ok(), "the template's line says it in as many words: {line}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("queue_send_now ")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# send_while_working") < at("# queue_send_now") && at("# queue_send_now") < at("# thread_width"), "it stands with the keys of the Thread's field");
}

#[test]
fn the_pick_of_the_settings_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for choice in [QueueSendNow::Interrupt, QueueSendNow::Steer] {
            let text = apply(start, &Pick::QueueSendNow(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().queue_send_now(), choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("queue_send_now = ")).count(), 1, "{text}");
            // Another pick of it again changes the one line and adds none, and the key beside it is not touched.
            let again = apply(&text, &Pick::QueueSendNow(QueueSendNow::Steer).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().queue_send_now(), QueueSendNow::Steer, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("queue_send_now = ")).count(), 1, "{again}");
            assert_eq!(Config::parse(&again).unwrap().send_while_working(), SendWhileWorking::Queue, "{again}");
        }
    }
}

#[test]
fn the_key_beside_it_keeps_its_own_word() {
    let config = Config::parse("send_while_working = \"steer\"\nqueue_send_now = \"interrupt\"").unwrap();
    assert_eq!((config.send_while_working(), config.queue_send_now()), (SendWhileWorking::Steer, QueueSendNow::Interrupt), "the two choices are two");
}

#[test]
fn the_reference_names_the_key_with_its_default_and_both_words() {
    let row = row_of("queue_send_now");
    assert!(row.contains("`\"interrupt\"`"), "the reference says the default: {row}");
    assert!(row.contains("steer") && row.contains("interrupt"), "and both words: {row}");
}
