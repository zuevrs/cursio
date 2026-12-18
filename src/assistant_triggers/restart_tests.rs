//! What a person takes away from the background work of an assistant, or puts to sleep, stays so when the program starts again, and what is changed while it is on runs nothing until it is tried again.
//! Every call of `Rig::run` is one run of the program, so each step of the clock here is a restart on the files as the last one left them. The stand-ins of `fixtures.rs` count how many times a model
//! could have been asked and how many times the files were looked at; no agent is started and no disk is watched.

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
