//! The key `thread_calls` (`build120_thread_calm`, t5; his form `thread_calm`, Q2 A and its setting): how the work of a turn is set in a Thread, `grouped`
//! (a run of two or more thoughts or calls is one closed line while the agent works) or `every` (one row for each call, as before the choice, folded at
//! the end of the turn). A person who says nothing has `grouped`; a window that a script drives, and a test, keep `every` where the file says nothing,
//! so that the scripts and scenes that name the rows of a call stand as they were (as `new_tab` keeps a Terminal for them); the choice of Settings
//! writes the key once, a word that is neither is told and not guessed at, and the reference has the row.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_run_of_calls_is_one_line_for_a_person_unless_the_file_says_every() {
    assert_eq!(ThreadCalls::unsaid(false), ThreadCalls::Grouped);
    assert_eq!(Config::default().thread_calls, None, "not said is not a choice");
    assert_eq!(Config::parse("").unwrap().thread_calls, None);
    assert_eq!(Config::parse("thread_calls = \"grouped\"").unwrap().thread_calls, Some(ThreadCalls::Grouped));
    assert_eq!(Config::parse("thread_calls = \"every\"").unwrap().thread_calls, Some(ThreadCalls::Every));
    assert_eq!(Config::parse("thread_calls = \"every\"").unwrap().thread_calls(), ThreadCalls::Every, "what the file says is what is read");
    assert_eq!(Config::parse("thread_calls = \"grouped\"").unwrap().thread_calls(), ThreadCalls::Grouped);
}

#[test]
fn a_script_that_drives_the_window_keeps_the_rows_of_before_where_the_file_says_nothing() {
    assert_eq!(ThreadCalls::unsaid(true), ThreadCalls::Every);
    // A person's own word comes first in either case, so that a scripted window can be told to group (the new scripts do).
    assert_eq!(Config::parse("thread_calls = \"grouped\"").unwrap().thread_calls, Some(ThreadCalls::Grouped));
    // In a test the file saying nothing is a script's window too: the older tests of the rows of a call stand, and the new ones say `grouped`.
    assert_eq!(Config::default().thread_calls(), ThreadCalls::Every);
}

#[test]
fn a_word_that_names_neither_is_an_error_of_the_file_as_for_the_other_choices() {
    for word in ["", "all", "Grouped", "EVERY", " every", "each", "every call", "grouped ", "\u{1f9f5}", "every\ngrouped"] {
        let text = format!("thread_calls = {word:?}");
        assert!(Config::parse(&text).is_err(), "{word:?} names neither way");
    }
    assert!(Config::parse("thread_calls = 1").is_err(), "a number is not a word");
    assert!(Config::parse("thread_calls = true").is_err(), "nor a yes or a no");
}

#[test]
fn the_template_names_the_key_at_its_default_after_the_thoughts_and_it_parses() {
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# thread_calls = \"grouped\"").count(), 1);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# show_thoughts") < at("# thread_calls"), "it stands after the key of the thoughts, which is the row beside it in Settings");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# thread_calls = ")).map(|line| format!("{}\n", &line[2..])).unwrap();
    assert_eq!(Config::parse(&line).unwrap().thread_calls, Some(ThreadCalls::Grouped), "the line says what is already so");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("thread_calls ")), "nothing is written until the person chooses");
}

#[test]
fn the_choice_of_settings_writes_the_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for calls in [ThreadCalls::Grouped, ThreadCalls::Every] {
            let text = apply(start, &Pick::ThreadCalls(calls).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().thread_calls, Some(calls), "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("thread_calls = ")).count(), 1, "{text}");
        }
    }
}

#[test]
fn the_reference_says_what_each_word_does_and_what_the_default_is() {
    let start = "| `thread_calls` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for thread_calls");
    for word in ["| `\"grouped\"` |", "`grouped`", "`every`", "one line", "CURSIO_SCRIPT"] {
        assert!(row.contains(word), "the row of thread_calls does not say {word}: {row}");
    }
}
