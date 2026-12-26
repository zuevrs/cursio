use super::*;

#[test]
fn old_skips_do_not_ask_for_approval_and_specific_pause_reasons_survive() {
    use crate::assistant_triggers::{limits::Held, record::Skip};
    let mut skipped = line(12, Stage::Skipped);
    skipped.skip = Some(Skip::Busy);
    skipped.words = format!("skipped: {}", Held::WaitsForYes.words());
    assert!(last_reason(&skipped).is_none());
    skipped.words = "skipped: another run had the folder".into();
    assert!(last_reason(&skipped).is_some());
    assert!(pause_note(Pause::Manual, Pause::Manual.words()).is_none());
    assert!(pause_note(Pause::Failures, "three unanswered runs").is_some());
}

#[test]
fn the_manual_stop_only_repeats_a_block_when_both_kind_and_cause_match() {
    use crate::assistant_triggers::door::Barred;
    let ended = Barred::Changed("old thread".into());
    let who = Who::Cannot(ended.clone());
    assert!(same_block(&who, &RunStop::Cannot(ended)));
    assert!(!same_block(&who, &RunStop::Cannot(Barred::Changed("new account".into()))));
    assert!(!same_block(&who, &RunStop::Cannot(Barred::Agent("old thread".into()))));
}

fn line(n: u64, stage: Stage) -> Line {
    Line { n, at: 100, stage, skip: None, words: String::new(), task: None, native: None }
}

#[test]
fn an_unresolved_trial_holds_another_try_and_activation() {
    assert!(!pending_run(None));
    for stage in [Stage::Claimed, Stage::Waiting, Stage::Running, Stage::NeedsYou] {
        assert!(pending_run(Some(&line(1, stage))));
    }
    assert!(!pending_run(Some(&line(1, Stage::Finished))));
}

#[test]
fn a_later_skip_keeps_the_last_run_visible_even_in_the_same_second() {
    let run = line(7, Stage::Failed);
    let skipped = line(8, Stage::Skipped);
    assert_eq!(previous_run(Some(&skipped), Some(&run)).unwrap().stage, Stage::Failed);
    assert!(previous_run(Some(&run), Some(&run)).is_none());
    assert!(previous_run(Some(&skipped), None).is_none());
}

#[test]
fn recovery_never_bypasses_access_an_open_run_or_a_limit() {
    let paused = First::Paused(Pause::Failures);
    assert_eq!(available(First::Paused(Pause::Manual), true, false, true, false, 0), [Do::Resume]);
    assert_eq!(available(First::Paused(Pause::Manual), true, false, true, true, 0), [Do::Check, Do::Resume]);
    assert_eq!(available(paused, true, false, true, false, 3), [Do::Check, Do::Resume]);
    assert_eq!(available(paused, true, false, false, false, 3), [Do::Resume]);
    assert!(available(paused, true, true, true, false, 3).is_empty());
    assert!(available(paused, false, false, true, false, 3).is_empty());
    assert!(available(First::SwitchOn, true, true, true, false, 3).is_empty());
    assert!(available(First::Trial, false, false, true, false, 3).is_empty());
    assert_eq!(available(First::Running, true, false, false, true, 3), [Do::Pause]);
}

#[test]
fn summary_prefers_the_run_but_falls_back_to_an_event_before_the_first_run() {
    let skipped = line(12, Stage::Skipped);
    for stage in [Stage::Waiting, Stage::Failed, Stage::Finished] {
        let run = line(11, stage);
        assert_eq!(recent_activity(Some(&skipped), Some(&run)).unwrap().n, run.n);
        assert_eq!(recent_activity(None, Some(&run)).unwrap().n, run.n);
    }
    assert_eq!(recent_activity(Some(&skipped), None).unwrap().n, skipped.n);
    assert!(recent_activity(None, None).is_none());
}

#[test]
fn pause_stays_available_during_work_but_removal_waits_for_a_closed_run() {
    for stage in [Stage::Claimed, Stage::Waiting, Stage::Running, Stage::NeedsYou] {
        let open = pending_run(Some(&line(3, stage)));
        assert_eq!(available(First::Running, false, open, false, true, 0), [Do::Pause]);
        assert!(!removable(Said::PausedByYou, Some(stage)));
        assert!(!removable(Said::Off, Some(stage)));
    }
    assert!(removable(Said::PausedByYou, Some(Stage::Stopped)));
    assert!(!removable(Said::Running, Some(Stage::Finished)));
}

#[test]
fn changed_identity_requires_an_explicit_action_and_respects_the_run_limits() {
    let paused = First::Paused(Pause::Changed);
    assert!(available(paused, false, false, true, false, 0).is_empty());
    assert!(available(paused, true, true, true, false, 0).is_empty());
    assert_eq!(available(paused, true, false, false, false, 0), [Do::Resume]);
    assert_eq!(available(paused, true, false, true, false, 0), [Do::Check, Do::Resume]);
    assert_eq!(available(First::Trial, true, false, true, false, 0), [Do::Try]);
}
