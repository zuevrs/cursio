//! One specialist, from the day it is set up to the day it comes back after a pause and a restart, on the stand-ins of `fixtures.rs`: the only thing that is ever asked is the stand-in for the agent, and
//! every call of `Rig::run` is one run of the program, so a restart is a plain second call. It is the path that a person walks, in one piece; each part of it is pinned on its own in the files beside
//! this one, and what this adds is that the parts hold together and that no step of the way asks a model that it should not.

use super::driver::Woke;
use super::fixtures::{How, Rig, T0};
use super::history::rows;
use super::limits::Held;
use super::preview::{ByItself, First};
use super::record::{Cause, Pause, Quota, TriggerId};
use crate::assistant_memory::history::{Outcome, Row, Spend, Why};
use crate::assistant_tasks::record::Access;

/// Files under `src` that have to rest for five seconds; the steps of these tests are ten seconds apart, and every one of them is a look.
const FILES: &str = r#"on file_changed "src/**/*.rs" debounce 5s"#;

/// The history of the assistant, from the files as they are now.
fn history(rig: &Rig) -> Vec<Row> {
    let book = rig.book();
    let tasks = rig.world.tasks.read();
    rows(&book, tasks.all(), &rig.world.people.read(), &rig.world.owner)
}

/// What a person is told comes first for the trigger, as the program that is running now reads it.
fn first_of(rig: &Rig, id: &TriggerId, now: i64) -> First {
    rig.run(|process| process.driver.preview(id, now)).unwrap().first
}

#[test]
fn one_specialist_is_tried_once_turned_on_for_changes_leaves_a_change_without_a_charge_and_comes_back_after_a_pause_and_restarts() {
    let rig = Rig::new("specialist");
    let id = rig.trigger_with(FILES, Access::Read, Quota { per_day: 12, at_once: 1, minutes: 30 });

    // Set up: it is shown, and nothing is asked and nothing is looked at however long it waits, for it is off.
    let seen = rig.run(|process| process.driver.preview(&id, T0)).unwrap();
    assert_eq!((seen.first, seen.charge.by_itself), (First::Trial, ByItself::Never("switched off")));
    rig.run(|process| {
        for k in 1..=6 {
            assert!(process.driver.step(T0 + 10 * k).woke.is_empty());
        }
    });
    assert_eq!((rig.agents.asked(), rig.sight.looks()), (0, 0), "no model and no look at the files while it is off");
    assert!(history(&rig).is_empty(), "and nothing is in the history");

    // Run it once by hand and look at what it did. Turning it on is a yes of its own.
    let tried = T0 + 100;
    assert_eq!(rig.run(|process| process.driver.run_now(&id, Cause::Trial, tried)).unwrap(), Woke::Started { n: 1 });
    assert_eq!(rig.agents.asked(), 1, "one model was asked, by hand");
    rig.end(&rig.task_of(&id, 1), How::Done("looked at the project"));
    rig.run(|process| process.driver.settle(tried + 1));
    assert_eq!(first_of(&rig, &id, tried + 2), First::SwitchOn, "tried as it is, and not on yet");
    rig.run(|process| process.driver.enable(&id, tried + 3)).unwrap();
    assert_eq!(first_of(&rig, &id, tried + 4), First::Running);

    rig.run(|process| {
        // Turned on for a change: the first look only notes the files, and one change that has rested is one run.
        assert!(process.driver.step(T0 + 110).woke.is_empty());
        rig.sight.files("files-1");
        assert!(process.driver.step(T0 + 120).woke.is_empty(), "seen for the first time: the rest starts now");
        assert_eq!(process.driver.step(T0 + 130).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
        assert_eq!(rig.agents.asked(), 2);

        // Changes that come while that run is going are left, without asking a model, and the hold is one line.
        rig.sight.files("files-2");
        process.driver.step(T0 + 140);
        rig.sight.files("files-3");
        process.driver.step(T0 + 150);
        assert_eq!(process.driver.step(T0 + 160).woke, vec![(id.clone(), Woke::Held(Held::AtOnce { most: 1 }))]);
        assert_eq!(rig.agents.asked(), 2, "left without a charge");
        let left: Vec<Row> = history(&rig).into_iter().filter(|row| matches!(row.outcome, Outcome::Left(_))).collect();
        assert_eq!(left.len(), 1, "one line, however many looks it covered");
        assert!(left[0].outcome == Outcome::Left(Why::Busy) && left[0].spend == Spend::NoRequest, "told as left because of a run that was not over, and as costing nothing");

        // The run ends, and what came meanwhile is one run.
        rig.end(&rig.task_of(&id, 2), How::Done("looked at the changes"));
        assert_eq!(process.driver.step(T0 + 230).woke, vec![(id.clone(), Woke::Started { n: 4 })]);
        assert_eq!(rig.agents.asked(), 3);
        rig.end(&rig.task_of(&id, 4), How::Done("looked at the changes"));
    });
    rig.run(|process| process.driver.settle(T0 + 240));

    // A pause by a person. The program restarts and it is still paused: nothing is looked at and nothing wakes.
    rig.run(|process| process.driver.pause(&id, T0 + 250)).unwrap();
    assert_eq!(first_of(&rig, &id, T0 + 260), First::Paused(Pause::Manual));
    let looks = rig.sight.looks();
    let step = rig.run(|process| process.driver.step(T0 + 300));
    assert!(step.woke.is_empty() && step.looks == 0, "{step:?}");
    assert_eq!((rig.sight.looks(), rig.agents.asked()), (looks, 3), "a pause looks at nothing and asks nothing");

    // It comes back: resumed, the program restarts. What came while it was paused is left, so the first look only notes the files; the next change that has rested is a run again.
    rig.run(|process| process.driver.resume(&id, T0 + 400)).unwrap();
    assert_eq!(first_of(&rig, &id, T0 + 410), First::Running);
    rig.sight.files("files-4");
    let woke = rig.run(|process| {
        assert!(process.driver.step(T0 + 420).woke.is_empty(), "what came while it was paused is left: this look only notes the files");
        rig.sight.files("files-5");
        assert!(process.driver.step(T0 + 430).woke.is_empty(), "seen for the first time: the rest starts now");
        process.driver.step(T0 + 440).woke
    });
    assert!(matches!(woke.as_slice(), [(who, Woke::Started { .. })] if who == &id), "{woke:?}");
    assert_eq!(rig.agents.asked(), 4, "four runs in all: the trial and three changes, and not one more");
    assert_eq!(rig.last(&id).cause, Cause::Files);
}
