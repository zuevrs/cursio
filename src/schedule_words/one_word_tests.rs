//! The one word of a run (`ending_word`, `word_of`): every ending has a word of its own in each language, the command line says the same word in lower case, and every line that tells a
//! run begins with it. The words are read against each other and against the table of the command line, never as letters.

use super::*;
use std::collections::HashSet;

const ENDINGS: [Ending; 7] = [Ending::Running, Ending::NeedsYou, Ending::Said, Ending::Quiet, Ending::Failed, Ending::Missed, Ending::Skipped];

/// A run of `nightly` that began at 9000 and, when it is over, ended a minute later.
fn run(status: Status, why: &str) -> Run {
    Run { id: 1, schedule: "nightly".into(), started: 9_000, finished: status.over().then_some(9_060), status, why: why.into(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }
}

/// A word with its capital, as the windows say it where the command line says it in lower case.
fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Every state a run is in and what may have started it, one case for each ending and the two that a skipped run is told by.
const CASES: [(Status, &str); 11] = [
    (Status::Running, "schedule"),
    (Status::NeedsYou, "manual"),
    (Status::Done, "schedule"),
    (Status::Quiet, "schedule"),
    (Status::Failed, "manual"),
    (Status::TimedOut, "schedule"),
    (Status::Skipped, "catch-up"),
    (Status::Skipped, "schedule"),
    (Status::Done, "file_changed"),
    (Status::Failed, "agent_done"),
    (Status::Done, "agent_failed"),
];

#[test]
fn the_endings_have_a_word_each_and_the_command_line_says_the_same_one_in_lower_case() {
    let words: HashSet<&str> = ENDINGS.iter().map(|ending| ending_word(*ending)).collect();
    assert_eq!(words.len(), ENDINGS.len(), "no two endings share a word: {words:?}");
    for ending in ENDINGS {
        assert_eq!(ending_word(ending), capital(ending.word()), "{ending:?}: the window and the command line say one word");
    }
}

#[test]
fn every_line_that_tells_a_run_begins_with_its_one_word() {
    let now = 10_000;
    for (status, why) in CASES {
        let run = run(status, why);
        let word = word_of(&run);
        assert!(history_words(&run, now).starts_with(word), "{status:?} by {why}: {}", history_words(&run, now));
        assert!(last_words(std::slice::from_ref(&run), "nightly", now).starts_with(word), "{status:?} by {why}: {}", last_words(std::slice::from_ref(&run), "nightly", now));
    }
}

#[test]
fn a_run_that_ran_out_of_time_is_told_as_a_failure_and_a_missed_one_apart_from_a_skipped_one() {
    assert_eq!(word_of(&run(Status::TimedOut, "schedule")), word_of(&run(Status::Failed, "schedule")));
    assert_ne!(word_of(&run(Status::Skipped, "catch-up")), word_of(&run(Status::Skipped, "schedule")), "a time that passed and a run that was still going are two things");
    assert_ne!(word_of(&run(Status::Quiet, "schedule")), word_of(&run(Status::Done, "schedule")), "nothing to say and something said are two things");
}

#[test]
fn each_word_and_the_lines_that_begin_with_it_are_said_in_russian_too() {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let now = 10_000;
    for ending in ENDINGS {
        assert_ne!(ending_word(ending), capital(ending.word()), "{ending:?} has a word in Russian");
    }
    for (status, why) in CASES {
        let run = run(status, why);
        let word = word_of(&run);
        assert!(history_words(&run, now).starts_with(word), "{status:?} by {why}: {}", history_words(&run, now));
        assert!(last_words(std::slice::from_ref(&run), "nightly", now).starts_with(word), "{status:?} by {why}: {}", last_words(std::slice::from_ref(&run), "nightly", now));
    }
}

#[test]
fn a_run_that_a_failed_agent_started_says_so_in_the_history() {
    let now = 10_000;
    assert!(history_words(&run(Status::Done, "agent_failed"), now).contains("by an agent that failed"), "{}", history_words(&run(Status::Done, "agent_failed"), now));
    assert!(!history_words(&run(Status::Done, "agent_done"), now).contains("failed"), "a finished agent is not a failed one");
}
