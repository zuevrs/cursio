//! The one key `thread_calls` as the one choice of what a Thread shows of the agent's work (his A1163d: `Show thinking`, `Calls in a Thread` and `Hide calls` were one fact in three rows). Its three words
//! (`quiet`, `no-thinking`, `answers`) say which calls and thoughts have rows, set the calls that are left as `grouped` does, and win over the two older keys, which are still read as they always were where
//! the one key has none of the three; a press of the choice writes the one key and takes the two older keys out; the word that the row lights is the nearest one to what a file says. What a Thread does
//! with the answers is in `chat_ui/tests/calls_hidden.rs` and `thoughts_off.rs`, and the row is `settings_ui/window_tests/calls_row.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const ALL: [ThreadCalls; 7] =
    [ThreadCalls::Answers, ThreadCalls::Quiet, ThreadCalls::NoThinking, ThreadCalls::Grouped, ThreadCalls::Every, ThreadCalls::DiffFocus, ThreadCalls::Detailed];

#[test]
fn the_three_words_are_read_come_back_as_said_and_give_a_thread_the_calls_of_grouped() {
    for (word, calls, hide, thoughts) in [
        ("quiet", ThreadCalls::Quiet, HideCalls::Worked, true),
        ("no-thinking", ThreadCalls::NoThinking, HideCalls::Nothing, false),
        ("answers", ThreadCalls::Answers, HideCalls::Answers, false),
    ] {
        let config = Config::parse(&format!("thread_calls = \"{word}\"")).unwrap();
        assert_eq!(config.thread_calls, Some(calls), "{word}");
        assert_eq!(calls.word(), word, "the word comes back as it was said");
        assert!(calls.says_what_shows() && calls.layout() == ThreadCalls::Grouped, "{word}");
        // A Thread asks these three and never gets one of the words: the calls are `grouped`, and what has a row is the answer of the two.
        assert_eq!((config.thread_calls(), config.hide_calls(), config.show_thoughts()), (ThreadCalls::Grouped, hide, thoughts), "{word}");
    }
    // The four ways are as they were, and say nothing about what has a row.
    for calls in [ThreadCalls::Grouped, ThreadCalls::Every, ThreadCalls::DiffFocus, ThreadCalls::Detailed] {
        assert!(!calls.says_what_shows() && calls.layout() == calls, "{calls:?}");
        let config = Config::parse(&format!("thread_calls = \"{}\"", calls.word())).unwrap();
        assert_eq!((config.thread_calls(), config.hide_calls(), config.show_thoughts()), (calls, HideCalls::Nothing, true), "{calls:?}");
    }
}

#[test]
fn a_word_of_the_old_rows_that_is_no_word_of_the_key_is_an_error_and_never_a_silent_default() {
    for bad in ["Quiet", "QUIET", "no thinking", "no_thinking", "nothinking", "answers-only", "answer", "worked", "none", "all", "off", " quiet", "quiet "] {
        assert!(Config::parse(&format!("thread_calls = {bad:?}")).is_err(), "{bad:?}");
    }
    // A key of the wrong type is an error as it always was, whichever of the three keys it is.
    for bad in ["thread_calls = true", "thread_calls = 3", "show_thoughts = \"no\"", "show_thoughts = 1", "hide_calls = true", "hide_calls = \"quiet\""] {
        assert!(Config::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_file_with_the_older_keys_and_none_of_the_three_words_reads_as_it_always_did() {
    // Each older key alone.
    assert_eq!(Config::parse("hide_calls = \"worked\"").unwrap().hide_calls(), HideCalls::Worked);
    assert_eq!(Config::parse("hide_calls = \"all\"").unwrap().hide_calls(), HideCalls::All);
    assert_eq!(Config::parse("hide_calls = \"answers\"").unwrap().hide_calls(), HideCalls::Answers);
    assert!(!Config::parse("show_thoughts = false").unwrap().show_thoughts());
    // All three together, with a way of setting the calls: each is read for itself.
    for way in ["grouped", "every", "diff-focus", "detailed"] {
        let config = Config::parse(&format!("show_thoughts = false\nhide_calls = \"worked\"\nthread_calls = \"{way}\"")).unwrap();
        assert!(!config.show_thoughts() && config.hide_calls() == HideCalls::Worked && config.thread_calls().word() == way, "{way}");
    }
}

#[test]
fn a_word_of_the_one_key_that_says_what_has_a_row_wins_over_the_older_keys_that_say_it_too() {
    for (file, hide, thoughts) in [
        ("thread_calls = \"quiet\"\nshow_thoughts = false\nhide_calls = \"all\"", HideCalls::Worked, true),
        ("thread_calls = \"no-thinking\"\nshow_thoughts = true\nhide_calls = \"all\"", HideCalls::Nothing, false),
        ("thread_calls = \"answers\"\nshow_thoughts = true\nhide_calls = \"none\"", HideCalls::Answers, false),
        ("hide_calls = \"worked\"\nthread_calls = \"quiet\"", HideCalls::Worked, true),
    ] {
        let config = Config::parse(file).unwrap();
        assert_eq!((config.hide_calls(), config.show_thoughts()), (hide, thoughts), "{file:?}");
    }
}

#[test]
fn the_word_that_is_lit_follows_the_keys_as_a_file_says_them() {
    use ThreadCalls::*;
    // The one key says the word, and where it says one of the three that say what has a row it is that word; else the older keys are read as ever and the nearest word is lit.
    for (file, lit) in [
        ("thread_calls = \"answers\"", Answers),
        ("thread_calls = \"quiet\"", Quiet),
        ("thread_calls = \"no-thinking\"", NoThinking),
        ("thread_calls = \"every\"", Every),
        ("thread_calls = \"detailed\"", Detailed),
        ("hide_calls = \"answers\"", Answers),
        ("hide_calls = \"worked\"", Quiet),
        ("hide_calls = \"all\"", Quiet),
        ("thread_calls = \"grouped\"\nshow_thoughts = false", NoThinking),
        // The thoughts that are off with the calls set another way: the way is lit, and the older key still holds until the choice is pressed.
        ("thread_calls = \"every\"\nshow_thoughts = false", Every),
        ("thread_calls = \"quiet\"\nhide_calls = \"answers\"", Quiet),
        ("thread_calls = \"no-thinking\"\nshow_thoughts = true\nhide_calls = \"all\"", NoThinking),
        ("thread_calls = \"grouped\"\nhide_calls = \"answers\"", Answers),
    ] {
        assert_eq!(Config::parse(file).unwrap().thread_shows(), lit, "{file:?}");
    }
    // A file that says nothing lights what a Thread has without it: the way of the unsaid (`every` in a test and under a script).
    assert_eq!(Config::default().thread_shows(), Config::default().thread_calls());
}

#[test]
fn a_press_of_the_choice_writes_the_one_key_and_takes_the_older_ones_out_whatever_the_file_had() {
    let had = "show_thoughts = false\nhide_calls = \"all\"\nthread_calls = \"every\"\nretry_failed_turns = false\n";
    for start in [TEMPLATE, "", had] {
        for calls in ALL {
            let text = apply(start, &Pick::ThreadCalls(calls).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.thread_calls, Some(calls), "{text}");
            assert_eq!(config.thread_shows(), calls, "the word that was pressed is the word that is lit: {text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("thread_calls = ")).count(), 1, "{text}");
            assert!(!text.lines().any(|line| line.starts_with("show_thoughts") || line.starts_with("hide_calls")), "the older keys are out of the file: {text}");
        }
    }
    // The key beside them is not touched by it, and a second press changes the one line and adds none.
    let once = apply(had, &Pick::ThreadCalls(ThreadCalls::Answers).changes()).unwrap();
    assert!(once.contains("retry_failed_turns = false"), "{once}");
    let twice = apply(&once, &Pick::ThreadCalls(ThreadCalls::Quiet).changes()).unwrap();
    assert_eq!(Config::parse(&twice).unwrap().thread_calls, Some(ThreadCalls::Quiet), "{twice}");
    assert_eq!(twice.lines().filter(|line| line.starts_with("thread_calls = ")).count(), 1, "{twice}");
}

#[test]
fn the_template_and_the_reference_say_the_three_words_and_which_key_wins() {
    let template: String = TEMPLATE.lines().filter(|line| line.starts_with('#') && !line.contains(" = ")).collect::<Vec<_>>().join("\n");
    for word in ["\"quiet\"", "\"no-thinking\"", "\"answers\"", "wins over"] {
        assert!(template.contains(word), "the template does not say {word}");
    }
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `thread_calls` |")).expect("the reference has the row");
    for word in ["`quiet`", "`no-thinking`", "`answers`", "wins over", "Thread detail"] {
        assert!(row.contains(word), "the row of thread_calls does not say {word}");
    }
}
