//! Files as the event. What a look finds is compared on this computer before anything else happens, so a model is asked for a change that is real, inside the project, and has settled, and never for
//! the same files again. The disk is a stand-in that says what the files are; the real disk is looked at in `watch_tests`.

use super::driver::{Remembered, Woke};
use super::fixtures::{How, Rig, T0};
use super::limits::Held;
use super::record::{Cause, Pause, Skip, Stage, State, TriggerId};
use super::status::Said;
use super::watch::Trouble;
use crate::assistant_tasks::record::Access;
use std::path::PathBuf;

/// A glob under `src` whose files have to rest for five seconds: with a look every ten seconds, a change that is seen twice in a row is ready.
const FILES: &str = r#"on file_changed "src/**/*.rs" debounce 5s"#;
/// The same, resting for half a minute, so that a file that keeps changing can be told from one that has rested.
const SLOW: &str = r#"on file_changed "src/**/*.rs" debounce 30s"#;

/// A trigger for files that was tried by hand and switched on at `T0`.
fn armed(rig: &Rig, when: &str) -> TriggerId {
    let id = rig.trigger(when);
    rig.run(|process| rig.arm(process, &id, T0));
    id
}

/// The folder as the trigger keeps it, and the glob: the one place and the one pattern that the disk may be asked about for it.
fn asked_of(rig: &Rig, id: &TriggerId, glob: &str) -> (PathBuf, String) {
    (PathBuf::from(&rig.book().get(id).unwrap().folder), glob.to_string())
}

/// The trigger changes files itself (its runs are marked as ones that edit), written straight to the file: a run that really edits needs a Worktree of its own, which the task layer makes and tests.
fn mark_access(rig: &Rig, id: &TriggerId, access: Access) {
    rig.world
        .triggers
        .change(|book| {
            let at = book.slot(id)?;
            let one = book.trigger_mut(at);
            one.access = access;
            // Simulate an already trialled permission, since a changed digest stops even a quiet watch.
            let digest = one.digest();
            one.trial.as_mut().expect("armed watch").digest = digest;
            Ok(())
        })
        .unwrap();
}

fn baseline(rig: &Rig, id: &TriggerId) -> Option<String> {
    rig.book().get(id).unwrap().cursor.baseline.clone()
}

#[test]
fn the_first_look_is_a_baseline_and_files_that_stay_as_they_are_never_wake_a_model() {
    let rig = Rig::new("files-quiet");
    let id = armed(&rig, FILES);
    let asked = rig.agents.asked();
    rig.run(|process| {
        assert!(process.driver.step(T0 + 10).woke.is_empty());
        assert_eq!(baseline(&rig, &id).as_deref(), Some("files-0"), "what the files are at the first look is only noted");
        let revision = rig.book().revision();
        for k in 2..=120 {
            let step = process.driver.step(T0 + 10 * k);
            assert!(step.woke.is_empty(), "{step:?}");
        }
        assert_eq!(rig.book().revision(), revision, "a look that finds nothing new writes nothing");
    });
    assert_eq!(rig.sight.looks(), 120, "every ten seconds, here");
    assert_eq!(rig.agents.asked(), asked, "and not one model was asked");
    assert_eq!(rig.book().receipts_of(&id).count(), 1, "the trial is the only line");
}

#[test]
fn a_trigger_of_time_never_looks_at_the_disk() {
    let rig = Rig::new("files-time-only");
    armed(&rig, "every 1h");
    rig.run(|process| {
        for k in 1..=50 {
            process.driver.step(T0 + 10 * k);
        }
    });
    assert_eq!(rig.sight.looks(), 0);
}

#[test]
fn a_look_is_made_only_in_the_folder_of_the_trigger_and_for_its_own_glob() {
    let rig = Rig::new("files-scope");
    let id = armed(&rig, FILES);
    rig.run(|process| {
        for k in 1..=5 {
            process.driver.step(T0 + 10 * k);
        }
    });
    let looks = rig.sight.asked();
    assert_eq!(looks.len(), 5);
    assert!(looks.iter().all(|look| *look == asked_of(&rig, &id, "src/**/*.rs")), "{looks:?}");
}

#[test]
fn a_change_is_one_run_once_it_has_rested_and_a_file_that_keeps_changing_waits() {
    let rig = Rig::new("files-rest");
    let id = armed(&rig, SLOW);
    let asked = rig.agents.asked();
    rig.run(|process| {
        assert!(process.driver.step(T0 + 10).woke.is_empty());
        rig.sight.files("files-1");
        assert!(process.driver.step(T0 + 20).woke.is_empty(), "seen for the first time: the rest starts now");
        rig.sight.files("files-2");
        assert!(process.driver.step(T0 + 30).woke.is_empty(), "it changed again: the rest starts over");
        assert!(process.driver.step(T0 + 40).woke.is_empty());
        assert!(process.driver.step(T0 + 50).woke.is_empty(), "twenty seconds of rest is not yet half a minute");
        let woke = process.driver.step(T0 + 60).woke;
        assert_eq!(woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    });
    assert_eq!(rig.agents.asked(), asked + 1);
    let line = rig.receipt(&id, 2);
    assert_eq!(line.cause, Cause::Files);
    assert_eq!(baseline(&rig, &id).as_deref(), Some("files-2"), "the files as they were handed to the run");
}

#[test]
fn a_change_that_a_run_was_handed_is_not_news_again_after_a_restart() {
    let rig = Rig::new("files-restart");
    let id = armed(&rig, FILES);
    rig.run(|process| {
        process.driver.step(T0 + 10);
        rig.sight.files("files-1");
        process.driver.step(T0 + 20);
        assert_eq!(process.driver.step(T0 + 30).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    });
    let asked = rig.agents.asked();
    for restart in 1..=3 {
        let step = rig.run(|process| process.driver.step(T0 + 100 * restart));
        assert!(step.woke.is_empty(), "{step:?}");
    }
    assert_eq!(rig.agents.asked(), asked);
    assert_eq!(rig.book().receipts_of(&id).count(), 2);
}

#[test]
fn a_restart_while_a_change_is_resting_starts_the_rest_over_and_still_makes_one_run() {
    let rig = Rig::new("files-restart-rest");
    let id = armed(&rig, FILES);
    rig.run(|process| {
        process.driver.step(T0 + 10);
        rig.sight.files("files-1");
        assert!(process.driver.step(T0 + 20).woke.is_empty());
    });
    let woke = rig.run(|process| {
        let first = process.driver.step(T0 + 30);
        assert!(first.woke.is_empty(), "the program knows nothing of the rest that had begun: {first:?}");
        process.driver.step(T0 + 40).woke
    });
    assert_eq!(woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    assert_eq!(rig.book().receipts_of(&id).filter(|line| line.cause == Cause::Files).count(), 1);
}

#[test]
fn a_driver_that_is_handed_what_the_one_before_remembered_goes_on_with_the_rest_that_had_begun() {
    let rig = Rig::new("files-remembered");
    let id = armed(&rig, FILES);
    let (_, past) = rig.run_remembering(Remembered::default(), |driver| {
        driver.step(T0 + 10);
        rig.sight.files("files-1");
        assert!(driver.step(T0 + 20).woke.is_empty(), "seen for the first time: the rest begins");
    });

    // The next step is made by another driver, as a window makes one on a worker for each step: it knows the rest that had begun, and the change is one run now. A driver that was not handed what
    // the first remembered waits a step more (`a_restart_while_a_change_is_resting_starts_the_rest_over_and_still_makes_one_run`).
    let (woke, past) = rig.run_remembering(past, |driver| driver.step(T0 + 30).woke);
    assert_eq!(woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    let (again, _) = rig.run_remembering(past, |driver| driver.step(T0 + 40).woke);
    assert!(again.is_empty(), "the same change is not a second run: {again:?}");
    assert_eq!(rig.book().receipts_of(&id).filter(|line| line.cause == Cause::Files).count(), 1);
}

#[test]
fn a_change_that_comes_while_a_run_is_going_waits_for_it_and_is_one_run_afterwards() {
    let rig = Rig::new("files-busy");
    let id = armed(&rig, FILES);
    rig.run(|process| {
        process.driver.step(T0 + 10);
        rig.sight.files("files-1");
        process.driver.step(T0 + 20);
        assert_eq!(process.driver.step(T0 + 30).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
        let asked = rig.agents.asked();
        rig.sight.files("files-2");
        process.driver.step(T0 + 40);
        rig.sight.files("files-3");
        process.driver.step(T0 + 50);
        let held = process.driver.step(T0 + 60);
        assert_eq!(held.woke, vec![(id.clone(), Woke::Held(Held::AtOnce { most: 1 }))]);
        assert_eq!(process.driver.step(T0 + 70).looks, 0, "after a hold the files are looked at again later, not at once");
        assert_eq!(rig.agents.asked(), asked);
        let lines: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| line.skip).collect();
        assert_eq!(lines, vec![Some(Skip::Busy)], "the hold is one line and not a line for each look");
        rig.end(&rig.task_of(&id, 2), How::Done("looked"));
        let after = process.driver.step(T0 + 130);
        assert_eq!(after.woke, vec![(id.clone(), Woke::Started { n: 4 })], "the changes that came in the meantime are one run");
        assert_eq!(rig.agents.asked(), asked + 1);
    });
    assert_eq!(baseline(&rig, &id).as_deref(), Some("files-3"));
}

#[test]
fn what_a_run_that_may_change_files_does_to_them_is_not_news_for_the_next_run() {
    let rig = Rig::new("files-edit");
    let id = armed(&rig, FILES);
    rig.run(|process| {
        process.driver.step(T0 + 10);
        rig.sight.files("files-1");
        process.driver.step(T0 + 20);
        assert_eq!(process.driver.step(T0 + 30).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
        let asked = rig.agents.asked();
        mark_access(&rig, &id, Access::Edit);
        rig.sight.files("files-2");
        for k in 4..=7 {
            let step = process.driver.step(T0 + 10 * k);
            assert!(step.woke.is_empty(), "while it works: {step:?}");
        }
        assert_eq!(baseline(&rig, &id).as_deref(), Some("files-2"), "taken as they are");
        rig.sight.files("files-3");
        rig.end(&rig.task_of(&id, 2), How::Done("changed some files"));
        let ended = process.driver.step(T0 + 80);
        assert!(ended.woke.is_empty(), "what it wrote as it ended is its own: {ended:?}");
        assert_eq!(baseline(&rig, &id).as_deref(), Some("files-3"));
        assert_eq!(rig.agents.asked(), asked);
        mark_access(&rig, &id, Access::Read);
        rig.sight.files("files-4");
        process.driver.step(T0 + 90);
        assert_eq!(process.driver.step(T0 + 100).woke, vec![(id.clone(), Woke::Started { n: 3 })], "a change after that is a new event");
    });
}

#[test]
fn a_look_that_cannot_be_made_is_one_line_and_is_tried_again_later() {
    let rig = Rig::new("files-trouble");
    let id = armed(&rig, FILES);
    let asked = rig.agents.asked();
    rig.sight.fail(Trouble::Missing("the folder of the project is not there".to_string()));
    rig.run(|process| {
        assert_eq!(process.driver.step(T0 + 10).looks, 1);
        for k in 2..=5 {
            assert_eq!(process.driver.step(T0 + 10 * k).looks, 0, "within a minute of a trouble: {k}");
        }
        assert_eq!(process.driver.step(T0 + 80).looks, 1);
        assert_eq!(process.driver.step(T0 + 200).looks, 1);
    });
    let lines: Vec<_> = rig.book().receipts_of(&id).filter(|line| line.stage == Stage::Skipped).map(|line| line.skip).collect();
    assert_eq!(lines, vec![Some(Skip::Trouble)], "one line, however often it was tried");
    assert_eq!(rig.agents.asked(), asked);
    assert!(rig.book().get(&id).unwrap().is_enabled(), "a folder that is gone for a while has not broken the trigger");
}

#[test]
fn a_glob_that_names_too_many_files_pauses_the_trigger_and_nothing_is_looked_at_after_that() {
    let rig = Rig::new("files-broad");
    let id = armed(&rig, FILES);
    let asked = rig.agents.asked();
    rig.sight.fail(Trouble::TooBroad("more than 2000 files match `src/**/*.rs`".to_string()));
    rig.run(|process| {
        process.driver.step(T0 + 10);
        for k in 2..=20 {
            process.driver.step(T0 + 10 * k);
        }
    });
    assert_eq!(rig.sight.looks(), 1);
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::TooBroad, .. }));
    assert_eq!(rig.agents.asked(), asked);
    let said = rig.run(|process| process.driver.statuses(T0 + 300)).remove(0).said;
    assert_eq!(said, Said::Paused(Pause::TooBroad));
}

#[test]
fn a_trigger_that_is_off_or_paused_looks_at_nothing() {
    let rig = Rig::new("files-off");
    let id = armed(&rig, FILES);
    rig.run(|process| {
        process.driver.disable(&id, T0 + 5).unwrap();
        for k in 1..=10 {
            process.driver.step(T0 + 10 * k);
        }
        assert_eq!(rig.sight.looks(), 0, "switched off");
        process.driver.enable(&id, T0 + 200).unwrap();
        process.driver.pause(&id, T0 + 210).unwrap();
        for k in 22..=30 {
            process.driver.step(T0 + 10 * k);
        }
        assert_eq!(rig.sight.looks(), 0, "paused");
        process.driver.resume(&id, T0 + 400).unwrap();
        process.driver.step(T0 + 410);
        assert_eq!(rig.sight.looks(), 1, "on again");
    });
}

#[test]
fn resuming_during_a_scan_backoff_takes_a_new_baseline_immediately() {
    let rig = Rig::new("files-resume-backoff");
    let id = armed(&rig, FILES);
    let before = rig.agents.asked();
    rig.run(|process| {
        rig.sight.fail(Trouble::Missing("folder unavailable".into()));
        assert_eq!(process.driver.step(T0 + 10).looks, 1);
        process.driver.pause(&id, T0 + 11).unwrap();
        rig.sight.files("during-pause");
        process.driver.resume(&id, T0 + 15).unwrap();
        assert_eq!(process.driver.step(T0 + 20).looks, 1);
        assert_eq!(baseline(&rig, &id).as_deref(), Some("during-pause"));
        rig.sight.files("after-resume");
        assert!(process.driver.step(T0 + 30).woke.is_empty());
        assert!(matches!(process.driver.step(T0 + 40).woke.as_slice(), [(trigger, Woke::Started { .. })] if trigger == &id));
    });
    assert_eq!(rig.agents.asked(), before + 1);
}

#[test]
fn an_unreadable_scan_requires_a_fresh_pair_of_matching_reads() {
    let rig = Rig::new("files-recover-debounce");
    let id = armed(&rig, SLOW);
    let before = rig.agents.asked();
    rig.run(|process| {
        process.driver.step(T0 + 10);
        rig.sight.files("changed");
        assert!(process.driver.step(T0 + 20).woke.is_empty());
        rig.sight.fail(Trouble::Unreadable("read failed".into()));
        assert_eq!(process.driver.step(T0 + 30).looks, 1);
        rig.sight.files("changed");
        assert_eq!(process.driver.step(T0 + 89).looks, 0);
        assert!(process.driver.step(T0 + 90).woke.is_empty());
        assert!(process.driver.step(T0 + 115).woke.is_empty());
        assert_eq!(process.driver.step(T0 + 120).woke, vec![(id.clone(), Woke::Started { n: 3 })]);
        rig.end(&rig.task_of(&id, 3), How::Done("checked"));
    });
    rig.run(|process| {
        for offset in [130, 170] {
            assert!(process.driver.step(T0 + offset).woke.is_empty());
        }
    });
    assert_eq!(rig.agents.asked(), before + 1);
}
