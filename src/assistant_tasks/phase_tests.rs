//! The places that a task can be in, and the moves between them.

use super::phase::{Outcome, Phase, Reason};
use Phase::*;

/// Every move that is allowed, and no other: the table is written out here a second time, so that a move that is added or taken away is a change that a person meant.
const MOVES: [(Phase, Phase); 21] = [
    (Proposed, Waiting),
    (Proposed, Ended),
    (Waiting, Running),
    (Waiting, Uncertain),
    (Waiting, Ended),
    (Running, NeedsAnswer),
    (Running, Interrupted),
    (Running, Ended),
    (Running, Uncertain),
    (NeedsAnswer, Running),
    (NeedsAnswer, Interrupted),
    (NeedsAnswer, Ended),
    (NeedsAnswer, Uncertain),
    (Interrupted, Running),
    (Interrupted, Ended),
    (Interrupted, Uncertain),
    (Uncertain, Waiting),
    (Uncertain, Running),
    (Uncertain, Interrupted),
    (Uncertain, Ended),
    (Ended, Running),
];

#[test]
fn a_task_moves_only_where_the_table_says_and_never_stays_put_as_a_move() {
    for from in Phase::ALL {
        for to in Phase::ALL {
            assert_eq!(from.can_go(to), MOVES.contains(&(from, to)), "{from:?} to {to:?}");
        }
    }
}

// Mended to the new fact: a task that has ended may be taken up again by a follow-up (`Ended` to `Running`), and goes nowhere else.
#[test]
fn a_task_that_has_ended_goes_only_back_to_running_and_nothing_goes_back_to_the_first_place() {
    for to in Phase::ALL {
        assert_eq!(Ended.can_go(to), to == Running, "ended to {to:?}");
        assert!(!to.can_go(Proposed), "{to:?} back to proposed");
    }
    assert!(Ended.is_ended() && Phase::ALL.iter().filter(|one| one.is_ended()).count() == 1);
}

#[test]
fn a_task_that_is_not_sure_may_go_back_to_waiting_and_a_waiting_one_cannot_skip_to_a_stop_or_an_answer() {
    assert!(Uncertain.can_go(Waiting), "a person may say that nothing was started");
    assert!(!Uncertain.can_go(Proposed));
    assert!(!Waiting.can_go(Waiting) && !Waiting.can_go(NeedsAnswer) && !Waiting.can_go(Interrupted), "a start is not a stop and a start is not an answer");
}

#[test]
fn every_place_has_its_own_words_and_the_names_in_the_file_are_snake_case() {
    let words: Vec<&str> = Phase::ALL.iter().map(|one| one.words()).collect();
    for (at, one) in words.iter().enumerate() {
        assert!(!one.is_empty() && !words[..at].contains(one), "{one}");
    }
    let names: Vec<String> = Phase::ALL.iter().map(|one| serde_json::to_string(one).unwrap()).collect();
    assert_eq!(names, ["\"proposed\"", "\"waiting\"", "\"running\"", "\"needs_answer\"", "\"interrupted\"", "\"ended\"", "\"uncertain\""]);
    for outcome in [Outcome::Done, Outcome::Blocked, Outcome::Failed, Outcome::Stopped, Outcome::Withdrawn, Outcome::Dropped] {
        assert!(!outcome.words().is_empty());
        assert_eq!(serde_json::from_str::<Outcome>(&serde_json::to_string(&outcome).unwrap()).unwrap(), outcome);
    }
    for reason in [Reason::Stopped, Reason::Gone, Reason::StartUnproven, Reason::StopUnproven] {
        assert!(!reason.words().is_empty());
    }
}
