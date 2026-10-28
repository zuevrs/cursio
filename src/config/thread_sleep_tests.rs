//! `thread_sleep` (g_asleep): how long a Thread must be quiet before its agent is let go of. What the key says, that a default is not written out,
//! that a word it does not know is an error and never a quiet default, and what the Settings' pick writes. What the window does with it is
//! `workspace/asleep_watch_tests.rs`; the row is `settings_ui/window_tests/thread_sleep_row.rs`.
use super::*;
use crate::config_edit::{Pick, apply};
use std::time::Duration;

#[test]
fn a_thread_is_let_go_of_after_half_an_hour_unless_the_file_says_otherwise_and_a_default_is_not_written_out() {
    assert_eq!(Config::default().thread_sleep(), ThreadSleep::After30);
    assert_eq!(Config::default().thread_sleep, None, "a default is not written out");
    assert_eq!(Config::parse("").unwrap().thread_sleep(), ThreadSleep::After30);
    assert_eq!(Config::default().thread_sleep().after(), Some(Duration::from_secs(30 * 60)));
}

#[test]
fn the_three_words_of_the_key_are_read_and_each_says_how_long() {
    for (word, choice, minutes) in [("off", ThreadSleep::Off, None), ("10m", ThreadSleep::After10, Some(10)), ("30m", ThreadSleep::After30, Some(30))] {
        let config = Config::parse(&format!("thread_sleep = \"{word}\"")).unwrap();
        assert_eq!(config.thread_sleep(), choice, "{word}");
        assert_eq!(config.thread_sleep.map(ThreadSleep::word), Some(word), "the word comes back as it was said");
        assert_eq!(choice.after(), minutes.map(|minutes| Duration::from_secs(minutes * 60)), "{word}");
        assert_eq!(ThreadSleep::parse(word), Some(choice), "{word}");
    }
    assert_eq!(ThreadSleep::parse(" OFF "), Some(ThreadSleep::Off), "a word is read as it is typed by hand");
}

#[test]
fn a_word_the_key_does_not_know_is_an_error_and_never_a_silent_default() {
    for bad in ["thread_sleep = \"5m\"", "thread_sleep = \"never\"", "thread_sleep = true", "thread_sleep = 30", "thread_sleep = \"\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(ThreadSleep::parse("5m"), None);
    assert_eq!(ThreadSleep::parse(""), None);
}

#[test]
fn the_template_says_the_key_in_as_many_words_as_the_default_and_after_the_key_of_the_page() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# thread_sleep")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line, "thread_sleep = \"30m\"\n", "one line, a comment in the template");
    let config = Config::parse(&line).unwrap();
    assert_eq!(config.thread_sleep, Some(ThreadSleep::After30), "the template's line says it in as many words");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("thread_sleep")), "nothing is written until a word is picked");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# new_page") < at("# thread_sleep") && at("# thread_sleep") < at("# diff_view"), "it stands with the Thread's own choices");
}

#[test]
fn the_pick_of_the_settings_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for choice in [ThreadSleep::Off, ThreadSleep::After10, ThreadSleep::After30] {
            let text = apply(start, &Pick::ThreadSleep(choice).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().thread_sleep(), choice, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("thread_sleep = ")).count(), 1, "{text}");
            // Another pick of it again changes the one line and adds none.
            let again = apply(&text, &Pick::ThreadSleep(ThreadSleep::Off).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().thread_sleep(), ThreadSleep::Off, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("thread_sleep = ")).count(), 1, "{again}");
            // The Thread's other choices beside it are not touched by it.
            assert!(Config::parse(&again).unwrap().new_page() && Config::parse(&again).unwrap().show_thoughts(), "{again}");
        }
    }
}
