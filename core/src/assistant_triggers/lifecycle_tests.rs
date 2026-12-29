//! The life of a background rule on the files that a person's windows share, from its trial to its pause and back, and what a tick that read the rule just before a person changed it may and may not do.
//! "Asked" is the number of times an agent was asked to start a Thread: the number of times a model could have been woken. Every moment is told to the driver and no agent is started, so a clock that
//! runs for a day costs nothing, and every call of `Rig::run` is one run of the program: a second call is a restart.

use super::Fault;
use super::claim::CHANGED_SINCE;
use super::door::{Barred, Door, Launched, Shot, TaskDoor};
use super::driver::{Driver, Stepped, Woke};
use super::fixtures::{How, Rig, T0};
use super::limits::{Caps, Held};
use super::make::Edit;
use super::notice::NoticeKind;
use super::preview::{ByItself, First, Preview, Who};
use super::record::{Cause, Pause, Quota, Skip, Stage, Stand, State, Trigger, TriggerId};
use super::status::{Said, Status};
use crate::assistant_tasks::dispatch::{Dispatcher, Here};
use crate::assistant_tasks::record::Access;
use std::sync::Mutex;

const HOUR: i64 = 3_600;

/// Limits that do not get in the way of a test that goes through many runs in a day.
fn roomy() -> Quota {
    Quota { per_day: 12, at_once: 1, minutes: 30 }
}

fn stepped(rig: &Rig, now: i64) -> Stepped {
    rig.run(|process| process.driver.step(now))
}

/// The numbers of the runs that a step started.
fn started(step: &Stepped) -> Vec<u64> {
    step.woke.iter().filter_map(|(_, woke)| if let Woke::Started { n } = woke { Some(*n) } else { None }).collect()
}

fn shown(rig: &Rig, now: i64) -> Status {
    rig.run(|process| process.driver.statuses(now)).remove(0)
}

/// What a person is shown before they try the trigger or switch it on.
fn previewed(rig: &Rig, id: &TriggerId, now: i64) -> Preview {
    rig.run(|process| process.driver.preview(id, now)).unwrap()
}

/// The trigger as the file holds it.
fn one(rig: &Rig, id: &TriggerId) -> Trigger {
    rig.book().get(id).unwrap().clone()
}

/// The run `n` by hand, to see what the trigger does: a Thread is started, it ends well, and what it did is seen to.
fn tried(rig: &Rig, id: &TriggerId, n: u64, at: i64) {
    rig.run(|process| assert_eq!(process.driver.run_now(id, Cause::Trial, at).unwrap(), Woke::Started { n }, "the trial starts a Thread"));
    rig.end(&rig.task_of(id, n), How::Done("looked at the project"));
    assert!(rig.run(|process| process.driver.settle(at + 1)) >= 1, "what the trial did is seen");
}

/// A trigger that was tried by hand and switched on at `T0`.
fn armed(rig: &Rig, when: &str) -> TriggerId {
    let id = rig.trigger_with(when, Access::Read, roomy());
    rig.run(|process| rig.arm(process, &id, T0));
    id
}

/// A door that does something else when it is first asked who would run, and is the real one for the rest: what a person presses, or what changes, between the moment a program read a trigger and the
/// moment it acts on what it read.
struct Meanwhile<'a, F> {
    door: &'a dyn Door,
    between: Mutex<Option<F>>,
}

impl<F: FnOnce() + Send> Door for Meanwhile<'_, F> {
    fn place(&self, trigger: &Trigger) -> Result<(), Barred> {
        self.door.place(trigger)
    }

    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred> {
        let between = self.between.lock().unwrap().take();
        if let Some(between) = between {
            between();
        }
        self.door.stand(trigger)
    }

    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched {
        self.door.launch(trigger, shot)
    }
}

/// One step of a program, with `between` done after the step has read the triggers and before it acts on what it read.
fn stepped_meanwhile(rig: &Rig, now: i64, between: impl FnOnce() + Send) -> Stepped {
    with_change(rig, between, |driver| driver.step(now))
}

fn with_change<T>(rig: &Rig, between: impl FnOnce() + Send, action: impl FnOnce(&Driver<'_>) -> T) -> T {
    let dispatcher = Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &rig.agents, "run-test").granting(&rig.grants).metered(&rig.budget);
    let here = Here { facts: rig.world.facts(), account: &rig.account, config: &rig.config };
    let door = TaskDoor { dispatcher: &dispatcher, here };
    let meanwhile = Meanwhile { door: &door, between: Mutex::new(Some(between)) };
    let driver = Driver::new(&rig.world.triggers, &rig.world.tasks, &meanwhile, &rig.sight, &rig.costs, Caps::default());
    action(&driver)
}

#[test]
fn from_its_trial_to_its_pause_and_a_restart_a_rule_asks_a_model_for_its_runs_and_for_nothing_else() {
    let rig = Rig::new("life-chain");
    let id = rig.trigger_with("every 1h", Access::Read, roomy());

    // Made, it is off: no moment, however long it is waited for, asks anyone for anything, and a rule that was never tried is not switched on.
    for hours in [1, 2, 3] {
        assert!(stepped(&rig, T0 + hours * HOUR).woke.is_empty(), "{hours}");
    }
    assert_eq!((rig.agents.asked(), rig.grants.checks(), rig.sight.looks()), (0, 0, 0), "nobody was asked");
    let off = T0 + 4 * HOUR;
    assert_eq!(previewed(&rig, &id, off).first, First::Trial);
    assert_eq!(rig.run(|process| process.driver.enable(&id, off)), Err(Fault::NotTrialled));
    assert_eq!(one(&rig, &id).state, State::Disabled);

    // The trial shows what it does. Then the person changes it: what was shown is not what would run, so it has to be tried again and said yes to again.
    tried(&rig, &id, 1, off + 10);
    assert_eq!(previewed(&rig, &id, off + 15).first, First::SwitchOn);
    let seen = one(&rig, &id).revision;
    let brief = Edit { brief: Some("Look at the tests too.".into()), ..Edit::default() };
    rig.world.triggers.change(|book| book.edit(&id, seen, brief, off + 20)).unwrap();
    assert_eq!(previewed(&rig, &id, off + 25).first, First::Trial, "the trial was of the brief as it was");
    assert_eq!(rig.run(|process| process.driver.enable(&id, off + 30)), Err(Fault::NotTrialled));
    tried(&rig, &id, 2, off + 40);
    for later in [off + HOUR, off + 2 * HOUR] {
        assert!(stepped(&rig, later).woke.is_empty(), "tried is not on: {later}");
    }
    assert_eq!(rig.agents.asked(), 2, "the two trials, which a person asked for, and nothing else");

    // Switching on is the person's own yes, for who they were shown would do the work. From there on the clock wakes it.
    let on = off + 3 * HOUR;
    let before = previewed(&rig, &id, on - 1);
    assert_eq!(before.first, First::SwitchOn);
    assert_eq!(before.charge.by_itself, ByItself::Never("switched off"));
    let agreed = match before.who.clone() {
        Who::Ready(stand) => stand,
        other => panic!("{other:?}"),
    };
    rig.run(|process| process.driver.enable(&id, on)).unwrap();
    let kept = one(&rig, &id);
    assert!(kept.is_enabled() && kept.trial_current());
    assert_eq!((kept.approved, kept.cursor.handled), (Some(agreed), Some(on)), "it was switched on for what was shown, from this moment");
    assert_eq!(previewed(&rig, &id, on + 1).charge.by_itself, ByItself::AfterChecks);

    // A tick that read the rule just before the person changed its limits wakes nothing and writes nothing, and the moment is not lost: the next step takes it.
    let due = on + HOUR;
    let seen = one(&rig, &id).revision;
    let written = rig.book().revision();
    let more = Quota { per_day: 10, at_once: 1, minutes: 30 };
    let stale = stepped_meanwhile(&rig, due + 2, || {
        rig.world.triggers.change(|book| book.edit(&id, seen, Edit { quota: Some(more), ..Edit::default() }, due + 1)).unwrap();
    });
    assert_eq!(stale.woke, vec![(id.clone(), Woke::Quiet(CHANGED_SINCE))], "{stale:?}");
    assert_eq!((rig.agents.asked(), rig.book().receipts().len()), (2, 2), "no model was asked and no line was written for it");
    assert_eq!(rig.book().revision(), written + 1, "the person's change is the only write");
    assert_eq!(one(&rig, &id).cursor.handled, Some(on), "the moment is still to be handled");
    assert_eq!(started(&stepped(&rig, due + 12)), vec![3], "the next step takes the moment that the stale one left");
    assert_eq!(one(&rig, &id).quota, more, "under the limits as they are now");

    // Nothing has changed: whatever the clock says between two moments, no model is asked and not a byte is written.
    rig.end(&rig.task_of(&id, 3), How::Done("nothing new"));
    stepped(&rig, due + 20);
    assert_eq!(rig.receipt(&id, 3).stage, Stage::Finished);
    let written = rig.book().revision();
    for gap in [60, 600, 1_800, 3_000] {
        assert!(stepped(&rig, due + gap).woke.is_empty(), "{gap}");
    }
    assert_eq!((rig.agents.asked(), rig.book().revision()), (3, written));

    // Three runs in a row fail of their own accord: the rule pauses itself, says so once, and wakes nothing however long it is left.
    rig.run(|process| {
        for k in 1..=3 {
            let at = due + k * HOUR;
            let n = k as u64 + 3;
            let step = process.driver.step(at);
            assert_eq!(step.woke, vec![(id.clone(), Woke::Started { n })], "{step:?}");
            rig.end(&rig.task_of(&id, n), How::Failed("the agent ended with code 1"));
            process.driver.settle(at + 1);
        }
    });
    let State::Paused { why, note, .. } = rig.book().get(&id).unwrap().state.clone() else { panic!("{:?}", rig.book().get(&id).unwrap().state) };
    assert_eq!(why, Pause::Failures);
    assert!(note.contains("resume"), "{note}");
    for later in [due + 4 * HOUR, due + 10 * HOUR, due + 30 * HOUR] {
        assert!(stepped(&rig, later).woke.is_empty(), "a paused rule wakes nothing: {later}");
    }
    assert_eq!(rig.agents.asked(), 6, "two trials and four runs");
    let told = rig.run(|process| process.driver.notices(32));
    assert_eq!(told.iter().filter(|notice| notice.kind == NoticeKind::Decision).count(), 1, "the pause is told: {told:?}");
    assert!(rig.run(|process| process.driver.notices(32)).is_empty(), "and only once");

    // A restart finds it as it was left, and a person's yes starts the count of failures again.
    let status = shown(&rig, due + 31 * HOUR);
    assert_eq!((status.said, status.failures, status.state), (Said::Paused(Pause::Failures), 3, "paused"));
    let back = due + 40 * HOUR;
    rig.run(|process| process.driver.resume(&id, back)).unwrap();
    assert_eq!(shown(&rig, back + 1).failures, 0, "what failed before the yes is not counted again");
    assert_eq!(started(&stepped(&rig, back + HOUR)), vec![7]);
    rig.end(&rig.task_of(&id, 7), How::Failed("the agent ended with code 1"));
    stepped(&rig, back + HOUR + 10);
    let after = shown(&rig, back + HOUR + 20);
    assert_eq!((after.failures, after.state), (1, "on"), "one failure is not three");

    // A moment that finds a run still going is left, with the reason, in the file: one line, no model asked, and the same words after a restart.
    assert_eq!(started(&stepped(&rig, back + 2 * HOUR)), vec![8]);
    let held = stepped(&rig, back + 3 * HOUR);
    assert_eq!(held.woke, vec![(id.clone(), Woke::Held(Held::AtOnce { most: 1 }))], "{held:?}");
    rig.end(&rig.task_of(&id, 8), How::Done("looked"));
    stepped(&rig, back + 3 * HOUR + 10);
    let line = rig.last(&id);
    assert_eq!((line.stage, line.skip), (Stage::Skipped, Some(Skip::Busy)));
    assert!(!line.why.is_empty(), "the line says why");
    let status = shown(&rig, back + 3 * HOUR + 20);
    assert_eq!(status.said, Said::Skipped(Skip::Busy));
    assert_eq!(status.last.as_ref().map(|last| last.skip), Some(Some(Skip::Busy)));
    assert_eq!(rig.book().receipts_of(&id).filter(|receipt| receipt.stage == Stage::Skipped).count(), 1, "one line for the moment that was left");
    assert_eq!(rig.agents.asked(), 8, "two trials and six runs: a moment that was left asked nobody");
}

#[test]
fn a_tick_that_read_the_rule_before_it_was_switched_off_or_paused_and_resumed_wakes_nothing_and_writes_nothing() {
    let rig = Rig::new("life-stale-off");
    let id = armed(&rig, "every 1h");
    let due = T0 + HOUR;

    // Switched off while the tick was on its way: the moment finds a rule that is off.
    let written = rig.book().revision();
    let off = stepped_meanwhile(&rig, due + 2, || rig.run(|process| process.driver.disable(&id, due + 1)).unwrap());
    assert_eq!(off.woke, vec![(id.clone(), Woke::Quiet("the trigger is switched off"))], "{off:?}");
    assert_eq!((rig.agents.asked(), rig.book().receipts().len()), (1, 1), "only the trial");
    assert_eq!(rig.book().revision(), written + 1, "the person's switch-off is the only write");

    // Switched on again (what was tried is still what it is), then paused and put back while a tick was on its way: the person's yes took the moment, and the tick is of the rule before it.
    let on = due + 10;
    rig.run(|process| process.driver.enable(&id, on)).unwrap();
    let next = on + HOUR;
    let written = rig.book().revision();
    let put_back = stepped_meanwhile(&rig, next + 2, || {
        rig.run(|process| {
            process.driver.pause(&id, next + 1).unwrap();
            process.driver.resume(&id, next + 1).unwrap();
        });
    });
    assert_eq!(put_back.woke, vec![(id.clone(), Woke::Quiet(CHANGED_SINCE))], "{put_back:?}");
    assert_eq!((rig.agents.asked(), rig.book().receipts().len()), (1, 1));
    assert_eq!(rig.book().revision(), written + 2, "the person's two presses are the only writes");
    assert!(stepped(&rig, next + 12).woke.is_empty(), "what came while it was paused is left");
    assert_eq!(rig.agents.asked(), 1);
}

#[test]
fn a_refusal_that_was_read_before_the_rule_was_switched_off_leaves_the_rule_and_its_lines_as_they_were() {
    let rig = Rig::new("life-stale-refused");
    let every = armed(&rig, "every 1h");
    let once = armed(&rig, "at 2027-01-15 12:00");
    let due = T0 + HOUR;
    // The budget of the project runs out and the person switches both rules off while the tick is on its way: the door says no, for a reason that is of the rules as they were.
    let step = stepped_meanwhile(&rig, due + 2, || {
        rig.budget.spend_all("the budget of this project is used up");
        rig.run(|process| {
            process.driver.disable(&every, due + 1).unwrap();
            process.driver.disable(&once, due + 1).unwrap();
        });
    });
    assert_eq!(step.woke, vec![(every.clone(), Woke::Quiet(CHANGED_SINCE)), (once.clone(), Woke::Quiet(CHANGED_SINCE))], "{step:?}");
    for id in [&every, &once] {
        assert_eq!(one(&rig, id).state, State::Disabled, "it stays as the person left it: a one-time rule is not done by a moment that was refused");
        assert_eq!(rig.book().receipts_of(id).count(), 1, "and no line of left moments was written for it: only its trial is there");
    }
    assert_eq!(rig.agents.asked(), 2, "the two trials");
}

#[test]
fn resuming_cannot_approve_a_different_revision_that_was_paused_again() {
    let rig = Rig::new("resume-revision");
    let id = armed(&rig, "every 1h");
    rig.run(|process| process.driver.pause(&id, T0 + 1)).unwrap();
    let between = || {
        rig.run(|process| {
            process.driver.resume(&id, T0 + 2).unwrap();
            process.driver.pause(&id, T0 + 3).unwrap();
        });
    };
    let result = with_change(&rig, between, |driver| driver.resume(&id, T0 + 4));
    assert_eq!(result, Err(Fault::Stale { revision: rig.book().get(&id).unwrap().revision }));
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { .. }));
}
