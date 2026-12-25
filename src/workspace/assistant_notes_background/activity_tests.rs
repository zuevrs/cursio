use super::*;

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
