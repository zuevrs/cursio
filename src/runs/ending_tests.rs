//! The ending of a run (`Ending`): the one word that every place says it by. Five endings (said, quiet, failed, missed, skipped) and the two states of a run that is not over, told from
//! the status of the run and from what started it.

use super::*;
use std::collections::HashSet;

const ENDINGS: [Ending; 7] = [Ending::Running, Ending::NeedsYou, Ending::Said, Ending::Quiet, Ending::Failed, Ending::Missed, Ending::Skipped];

fn run(status: Status, why: &str) -> Run {
    Run { id: 1, schedule: "nightly".into(), started: 100, finished: status.over().then_some(160), status, why: why.into(), seats: Vec::new(), note: None, read: false, finding: None, spent: None }
}

#[test]
fn a_status_and_what_started_the_run_come_to_one_ending_and_a_time_limit_is_a_failure() {
    for (status, why, ending) in [
        (Status::Running, "schedule", Ending::Running),
        (Status::NeedsYou, "manual", Ending::NeedsYou),
        (Status::Done, "schedule", Ending::Said),
        (Status::Done, "catch-up", Ending::Said),
        (Status::Quiet, "schedule", Ending::Quiet),
        (Status::Failed, "manual", Ending::Failed),
        (Status::TimedOut, "schedule", Ending::Failed),
        (Status::Skipped, "catch-up", Ending::Missed),
        (Status::Skipped, "schedule", Ending::Skipped),
        (Status::Skipped, "file_changed", Ending::Skipped),
    ] {
        assert_eq!(run(status, why).ending(), ending, "{status:?} started by {why}");
    }
}

#[test]
fn only_a_skipped_run_can_be_missed_and_every_ending_has_a_word_of_its_own() {
    for status in [Status::Running, Status::NeedsYou, Status::Done, Status::Failed, Status::TimedOut, Status::Quiet] {
        assert_eq!(status.ending(true), status.ending(false), "{status:?}: a run that was not skipped is the same whatever started it");
    }
    let words: HashSet<&str> = ENDINGS.iter().map(|ending| ending.word()).collect();
    assert_eq!(words.len(), ENDINGS.len(), "{words:?}");
    assert!(words.iter().all(|word| word.chars().all(|letter| letter.is_ascii_lowercase() || letter == ' ')), "lower case, as the command line says it: {words:?}");
}
