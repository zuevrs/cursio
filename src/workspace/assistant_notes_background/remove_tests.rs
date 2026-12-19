//! What may be taken away on the card of background work, and which refusals are said in the card's own words (`removable`, `wake_fault_words`): only work that is off, paused or over and has no run going or
//! waiting, and a full book of triggers is told as the card can mend it. Plain values of the test's own; no window, no agent.

use super::*;
use crate::assistant_triggers::record::Skip;

/// Every way that the latest run of a trigger can stand.
const STAGES: &[Stage] = &[
    Stage::Claimed,
    Stage::Waiting,
    Stage::Running,
    Stage::NeedsYou,
    Stage::Finished,
    Stage::Blocked,
    Stage::Failed,
    Stage::TimedOut,
    Stage::Stopped,
    Stage::Interrupted,
    Stage::Unproven,
    Stage::Offline,
    Stage::Skipped,
];

#[test]
fn only_work_that_is_off_paused_or_over_is_offered_removal_and_never_while_a_run_goes_or_waits() {
    let nothing_is_on = [Said::Off, Said::Done, Said::PausedByYou, Said::Paused(Pause::Failures), Said::Paused(Pause::Scope)];
    for said in nothing_is_on {
        assert!(removable(said, None), "{said:?}, and no run was ever asked for");
        for &stage in STAGES {
            assert_eq!(removable(said, Some(stage)), !stage.is_open(), "{said:?}, after a run that is {stage:?}");
        }
    }

    // What is on is paused first, whatever its last run came to.
    let on = [
        Said::WaitingForYou,
        Said::Running,
        Said::Finished,
        Said::NoChange,
        Said::Skipped(Skip::Limit),
        Said::Asleep,
        Said::Offline,
        Said::TimedOut,
        Said::Failed,
        Said::Stopped,
        Said::Quiet,
    ];
    for said in on {
        for run in std::iter::once(None).chain(STAGES.iter().copied().map(Some)) {
            assert!(!removable(said, run), "{said:?} is on, so it is paused first ({run:?})");
        }
    }
}

#[test]
fn a_full_book_of_triggers_is_told_as_the_card_can_mend_it_and_a_full_book_of_runs_is_not_mistaken_for_it() {
    for what in ["triggers", "triggers for one assistant"] {
        let full = WakeFault::Full { what, most: 12 };
        assert_ne!(wake_fault_words(&full), sentence(&full.to_string()), "{what}: the card has Remove, and does not send a person to a delete that is not there");
    }
    // Taking triggers away does not make room in the book of runs, so what the data layer says of it is said as it is.
    let runs = WakeFault::Full { what: "wakes that are still going", most: 500 };
    assert_eq!(wake_fault_words(&runs), sentence(&runs.to_string()));
}
