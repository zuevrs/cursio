//! What a person takes away from the background work of an assistant, or puts to sleep, stays so when the program starts again, and what is changed while it is on runs nothing until it is tried again.
//! Every call of `Rig::run` is one run of the program, so each step of the clock here is a restart on the files as the last one left them. The stand-ins of `fixtures.rs` count how many times a model
//! could have been asked and how many times the files were looked at; no agent is started. The disk test uses a private project.

use super::driver::{Stepped, Woke};
use super::fixtures::{Rig, T0};
use super::make::Edit;
use super::record::{Pause, State, TriggerId};

const HOUR: i64 = 3_600;

/// Files under `src` that have to rest for five seconds.
const FILES: &str = r#"on file_changed "src/**/*.rs" debounce 5s"#;

/// A trigger that was tried by hand and switched on at `now`: one Thread was asked of the agent, for the trial, and it ended well.
fn armed(rig: &Rig, when: &str, now: i64) -> TriggerId {
    let id = rig.trigger(when);
    rig.run(|process| rig.arm(process, &id, now));
    id
}

/// One step of the clock, in a program that starts for it.
fn stepped(rig: &Rig, now: i64) -> Stepped {
    rig.run(|process| process.driver.step(now))
}

#[test]
fn a_trigger_that_was_taken_away_is_neither_woken_nor_looked_at_when_the_program_starts_again() {
    let rig = Rig::new("restart-taken-away");
    let hourly = armed(&rig, "every 1h", T0);
    let watched = armed(&rig, FILES, T0);
    let other = armed(&rig, "every 2h", T0);
    assert_eq!(stepped(&rig, T0 + 30).looks, 1, "the files of a trigger that is there are looked at");
    let (asked, looks) = (rig.agents.asked(), rig.sight.looks());
    for id in [&hourly, &watched] {
        let revision = rig.book().get(id).unwrap().revision;
        rig.world.triggers.change(|book| book.delete(id, revision)).unwrap();
    }

    // The hour that the first one was to wake at comes, and the files of the second change; neither is anybody's business any more.
    rig.sight.files("files-1");
    let step = stepped(&rig, T0 + HOUR);
    assert!(step.woke.is_empty() && step.looks == 0, "{step:?}");
    let mut woke = Vec::new();
    for hours in 2..=48 {
        woke.extend(stepped(&rig, T0 + hours * HOUR).woke);
    }
    assert!(woke.iter().all(|(who, _)| *who == other), "only the trigger that is still there wakes: {woke:?}");
    assert!(woke.contains(&(other.clone(), Woke::Started { n: 2 })), "and it does, so these steps start what is due: {woke:?}");
    assert_eq!((rig.agents.asked(), rig.sight.looks()), (asked + 1, looks), "one model for the one that is left, and no look at files that nobody waits for");
    let book = rig.book();
    assert!(book.get(&hourly).is_none() && book.get(&watched).is_none() && book.get(&other).is_some());
}

#[test]
fn a_trigger_that_a_person_paused_stays_paused_through_restarts_and_comes_back_without_the_hours_it_missed() {
    let rig = Rig::new("restart-paused");
    let hourly = armed(&rig, "every 1h", T0);
    let watched = armed(&rig, FILES, T0);
    for id in [&hourly, &watched] {
        rig.run(|process| process.driver.pause(id, T0 + 10)).unwrap();
    }
    let (asked, looks) = (rig.agents.asked(), rig.sight.looks());
    rig.sight.files("files-1");
    for hours in 1..=48 {
        let step = stepped(&rig, T0 + hours * HOUR);
        assert!(step.woke.is_empty() && step.looks == 0, "after {hours} hours: {step:?}");
    }
    assert_eq!((rig.agents.asked(), rig.sight.looks()), (asked, looks), "a pause asks no model and looks at no file");
    for id in [&hourly, &watched] {
        assert!(matches!(rig.book().get(id).unwrap().state, State::Paused { why: Pause::Manual, .. }), "still paused, as the person left it");
    }

    // One of them is put back. The hours that it slept through are nobody's business, and the other one stays paused.
    let back = T0 + 49 * HOUR;
    rig.run(|process| process.driver.resume(&hourly, back)).unwrap();
    assert!(stepped(&rig, back + 5).woke.is_empty(), "what came while it was paused is not run late");
    assert_eq!(stepped(&rig, back + HOUR).woke, vec![(hourly.clone(), Woke::Started { n: 2 })]);
    assert_eq!((rig.agents.asked(), rig.sight.looks()), (asked + 1, looks), "the one that was not put back still looks at nothing");
    assert!(matches!(rig.book().get(&watched).unwrap().state, State::Paused { .. }));
}

#[test]
fn a_trigger_that_was_changed_while_it_was_on_runs_nothing_until_it_is_tried_and_switched_on_again() {
    let rig = Rig::new("restart-edited");
    let id = armed(&rig, "every 1h", T0);
    let revision = rig.book().get(&id).unwrap().revision;
    let brief = Edit { brief: Some("Look at the tests too.".into()), ..Edit::default() };
    rig.world.triggers.change(|book| book.edit(&id, revision, brief, T0 + 10)).unwrap();
    assert_eq!(rig.book().get(&id).unwrap().state, State::Disabled, "what a trigger does was changed: it is off");
    let asked = rig.agents.asked();
    for hours in 1..=6 {
        assert!(stepped(&rig, T0 + hours * HOUR).woke.is_empty(), "after {hours} hours");
    }
    assert_eq!(rig.agents.asked(), asked, "no model was asked for it while it was off");

    // Tried again and switched on, it counts from there: the hours that it was off are not run late.
    let back = T0 + 7 * HOUR;
    rig.run(|process| rig.arm(process, &id, back));
    assert!(stepped(&rig, back + 5).woke.is_empty());
    assert_eq!(stepped(&rig, back + HOUR).woke, vec![(id.clone(), Woke::Started { n: 3 })]);
    assert_eq!(rig.agents.asked(), asked + 2, "the new trial, and the first hour after it");
}

#[test]
fn disk_burst_after_sleep_retries_only_a_proven_non_start() {
    use super::driver::Driver;
    use super::fixtures::{How, Reply};
    use super::watch::Disk;

    let rig = Rig::new("disk-retry");
    let id = armed(&rig, FILES, T0);
    let path = rig.world.root.join("src/input.rs");
    let write = |bytes: &[u8]| std::fs::write(&path, bytes).unwrap();
    let run = |times: &[i64]| {
        rig.run(|process| {
            let driver = Driver::new(process.driver.triggers, process.driver.tasks, process.driver.door,
                &Disk, process.driver.meter, process.driver.caps);
            times.iter().flat_map(|at| driver.step(T0 + at).woke).collect::<Vec<_>>()
        })
    };
    write(b"alpha");
    let asked = rig.agents.asked();
    assert!(run(&[5]).is_empty());
    write(b"bravo");
    assert!(run(&[10, HOUR]).is_empty());
    write(b"alpha");
    assert!(run(&[HOUR + 5, HOUR + 10]).is_empty());
    assert_eq!(rig.agents.asked(), asked);

    rig.agents.script([Reply::Nothing("launch refused"), Reply::Thread, Reply::LostAfter("connection closed")]);
    write(b"delta");
    assert!(matches!(run(&[3615, 3620]).as_slice(), [(_, Woke::Refused { n: Some(2), .. })]));
    assert_eq!(rig.receipt(&id, 2).stage, super::record::Stage::Failed);
    assert_eq!(run(&[3690, 3695]), vec![(id.clone(), Woke::Started { n: 3 })]);
    let book = rig.book();
    let trigger = book.get(&id).unwrap();
    let task = rig.task(&rig.task_of(&id, 3));
    assert_eq!(task.owner, trigger.assistant);
    assert_eq!(task.project, trigger.project);
    assert_eq!(task.caller, trigger.source);
    assert_eq!(task.folder, trigger.folder);
    assert!(run(&[3695, 3700]).is_empty());
    rig.end(&rig.task_of(&id, 3), How::Done("checked"));
    assert!(run(&[3700, 3705]).is_empty());
    write(b"omega");
    assert!(matches!(run(&[3710, 3715]).as_slice(), [(_, Woke::Unproven { .. })]));
    assert!(run(&[7200, 7205, 7210]).is_empty());
    assert_eq!(rig.agents.asked(), asked + 3);
}

#[test]
fn a_fixed_offset_tick_after_sleep_is_consumed_once_across_clock_rollback() {
    let rig = Rig::new("offset-sleep");
    let id = armed(&rig, "daily 01:17", T0);
    // Rig uses UTC+03:00. This local day begins on the previous UTC date.
    let day = 24 * HOUR;
    let due = T0.div_euclid(day) * day + 4 * day + 22 * HOUR + 17 * 60;
    let asked = rig.agents.asked();
    assert_eq!(stepped(&rig, due + 4).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    assert_eq!(rig.book().get(&id).unwrap().cursor.handled, Some(due));
    for at in [due - HOUR, due, due + 12] {
        assert!(stepped(&rig, at).woke.is_empty());
    }
    assert_eq!(rig.agents.asked(), asked + 1);
}

#[test]
fn quota_across_restart_keeps_the_latest_edit_until_a_person_pauses() {
    use super::record::Quota;
    use crate::assistant_tasks::record::Access;

    let rig = Rig::new("held-pause");
    let id = rig.trigger_with(FILES, Access::Read, Quota { per_day: 1, ..Quota::default() });
    rig.run(|process| rig.arm(process, &id, T0));
    let asked = rig.agents.asked();
    stepped(&rig, T0 + 5);
    let initial = rig.book().get(&id).unwrap().cursor.baseline.clone();
    for at in [10, 100] {
        rig.sight.files(&format!("revision-{at}"));
        rig.run(|process| {
            assert!(process.driver.step(T0 + at).woke.is_empty());
            assert!(matches!(process.driver.step(T0 + at + 5).woke.as_slice(), [(_, Woke::Held(_))]));
        });
        assert_eq!(rig.book().get(&id).unwrap().cursor.baseline, initial);
    }
    rig.run(|process| process.driver.pause(&id, T0 + 120)).unwrap();
    let next = T0 + 26 * HOUR;
    assert_eq!(stepped(&rig, next).looks, 0);
    rig.run(|process| process.driver.resume(&id, next)).unwrap();
    rig.run(|process| {
        assert!(process.driver.step(next + 5).woke.is_empty());
        assert!(process.driver.step(next + 10).woke.is_empty());
        assert_eq!(rig.agents.asked(), asked);
        rig.sight.files("post-resume");
        assert!(process.driver.step(next + 15).woke.is_empty());
        assert!(matches!(process.driver.step(next + 20).woke.as_slice(), [(who, Woke::Started { .. })] if who == &id));
    });
    assert_eq!(rig.agents.asked(), asked + 1);
}

#[test]
fn a_delayed_refusal_cannot_rewind_another_watch_or_a_newer_baseline() {
    use super::claim::{Advance, Decision};
    use super::door::{Barred, Launched};
    use super::fixtures::{bare, bare_trigger, someone, time_want};
    use super::limits::Caps;
    use super::record::{Cause, Quota};
    use crate::assistants::id::AssistantId;

    let mut book = bare();
    let owner = someone();
    let other = AssistantId::fresh(|candidate| candidate == &owner).unwrap();
    let first = bare_trigger(&mut book, &owner, FILES, Quota::default());
    let second = bare_trigger(&mut book, &other, FILES, Quota::default());
    for id in [&first, &second] {
        book.set_baseline(id, "old").unwrap();
    }
    let mut claims = Vec::new();
    for id in [&first, &second] {
        let before = book.get(id).unwrap().clone();
        let mut want = time_want(&book, id, T0 + 5);
        want.cause = Cause::Files;
        want.advance = Advance::Baseline("shared".into());
        want.key = super::event::files_key("shared");
        want.defer = true;
        let Decision::Go(grant) = book.decide(&want, &Caps::default(), T0 + 5).unwrap() else { panic!() };
        claims.push((before, want.advance, grant.n));
    }
    // Exercise both the immediate refusal and a second window timing out
    // the claims before the original dispatch calls return.
    for delay in [0, super::settle::CLAIM_GRACE + 1] {
        let mut book = book.clone();
        let now = T0 + 5 + delay;
        if delay > 0 {
            for (observed, _, n) in &claims {
                let line = book.receipt(&observed.id, *n).unwrap();
                let update = super::settle::follow(line, None, &Default::default(), now).unwrap();
                book.apply(&update, now).unwrap();
                assert_eq!(book.receipt(&observed.id, *n).unwrap().stage, super::record::Stage::Unproven);
            }
        }
        let refusal = Launched::Refused(Barred::NotStarted("declined".into()));
        let (observed, advance, n) = &claims[0];
        book.land_claim(observed, advance, *n, &refusal, now + 1).unwrap();
        let baseline = |id: &TriggerId| book.get(id).unwrap().cursor.baseline.clone();
        assert_eq!(baseline(&first).as_deref(), Some("old"));
        assert_eq!(baseline(&second).as_deref(), Some("shared"));
        book.set_baseline(&second, "later").unwrap();
        let (observed, advance, n) = &claims[1];
        book.land_claim(observed, advance, *n, &refusal, now + 2).unwrap();
        assert_eq!(book.get(&second).unwrap().cursor.baseline.as_deref(), Some("later"));
    }
}

#[test]
fn a_late_task_is_recovered_after_a_missed_tick_without_repeating_dispatch() {
    use super::fixtures::How;
    use super::record::Stage;
    use super::settle::CLAIM_GRACE;

    let rig = Rig::new("late-launch-receipt");
    let id = armed(&rig, "every 1h", T0);
    let due = T0 + HOUR;
    assert_eq!(stepped(&rig, due).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    let asked = rig.agents.asked();
    let task = rig.task_of(&id, 2);
    // Recreate the two durable writes as seen by a window whose task snapshot
    // predates the hand-off. The task itself survives in the other store.
    rig.world.triggers.change(|book| {
        let slot = book.receipt_slot(&id, 2).unwrap();
        let line = book.receipt_mut(slot);
        line.stage = Stage::Claimed;
        line.task = None;
        line.native = None;
        let now = due + HOUR + super::event::ON_TIME + 1;
        let update = super::settle::follow(line, None, &Default::default(), due + CLAIM_GRACE + 1).unwrap();
        book.apply(&update, now)?;
        book.missed(&id, due + HOUR, 0, false, now)
    }).unwrap();
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Unproven);
    assert_eq!(rig.last(&id).stage, Stage::Skipped);
    let reopen = due + HOUR + super::event::ON_TIME + 2;
    assert!(stepped(&rig, reopen).woke.is_empty());
    let recovered = rig.receipt(&id, 2);
    assert_eq!(recovered.task.as_ref(), Some(&task));
    assert_eq!(recovered.stage, Stage::Running);
    assert!(recovered.settled.is_none());
    rig.end(&task, How::Done("checked"));
    assert!(stepped(&rig, reopen + 1).woke.is_empty());
    assert_eq!(rig.receipt(&id, 2).stage, Stage::Finished);
    assert!(stepped(&rig, due).woke.is_empty());
    assert_eq!(rig.agents.asked(), asked);
    let next = due + 2 * HOUR;
    assert_eq!(stepped(&rig, next).woke, vec![(id, Woke::Started { n: 4 })]);
    assert!(stepped(&rig, next).woke.is_empty());
    assert_eq!(rig.agents.asked(), asked + 1);
}
