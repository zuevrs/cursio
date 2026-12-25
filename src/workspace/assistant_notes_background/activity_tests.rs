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
