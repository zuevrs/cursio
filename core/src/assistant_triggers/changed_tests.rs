//! A rule's moment that has taken its place and is on its way to be handed out as a run, when the assistant that the rule is for is changed in that moment: given another model, put away, or let go of
//! its Project. The rule itself is as it was (its revision says so), so only what it would run as can tell: it is asked once more right before the door, and the task that the door writes is held to what
//! the rule was switched on for, since the task layer takes who does the work from the assistant at the moment it writes the task. A run that comes by itself is held to what the person switched the rule
//! on for: it is refused, written down and paused for a person to look at, and a task that was written is taken back, so that no yes, Thread or second task is made for it. A person's own check is their own
//! act and goes on as things are. The files and the stand-ins are those of `fixtures`: no agent is started, no account is read and no network is asked.

use super::door::{Barred, Door, Launched, Shot, TaskDoor};
use super::driver::{Driver, Stepped, Woke};
use super::fixtures::{Rig, T0};
use super::limits::Caps;
use super::record::{Cause, Pause, Quota, Skip, Stage, Stand, State, Trigger, TriggerId, press_of};
use crate::assistant_tasks::dispatch::{Dispatcher, Here};
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::record::{Access, Operation};
use crate::assistants::lifecycle::Edit as Form;
use crate::assistants::record::Seat;
use std::sync::Mutex;

const HOUR: i64 = 3_600;

/// What a person can do to the assistant of a rule: the three that change who would run (another model, put away, the Project taken back) and one that does not (its role).
#[derive(Clone, Copy, Debug)]
enum Change {
    Retuned,
    PutAway,
    Withdrawn,
    Reworded,
}

/// Limits that leave room for the runs of a day.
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

/// A rule that was tried by hand (its run 1) and switched on at `T0`, that wakes every hour.
fn armed(rig: &Rig) -> TriggerId {
    let id = rig.trigger_with("every 1h", Access::Read, roomy());
    rig.run(|process| rig.arm(process, &id, T0));
    id
}

/// What the person does to the assistant of the rule `id`, written to the files as a window's form or card would write it.
fn done(rig: &Rig, id: &TriggerId, what: Change) {
    let owner = &rig.world.owner;
    let people = &rig.world.people;
    let seen = people.read().get(owner).unwrap().revision;
    match what {
        Change::Retuned => {
            let works = Seat { agent: "codex".into(), model: Some("gpt-next".into()) };
            people.edit(owner, seen, Form { works: Some(Some(works)), ..Form::default() }).unwrap();
        }
        Change::Reworded => people.edit(owner, seen, Form { role: Some("reviews every diff twice".into()), ..Form::default() }).unwrap(),
        Change::PutAway => people.archive(owner, seen).unwrap(),
        Change::Withdrawn => {
            let project = rig.book().get(id).unwrap().project.clone();
            people.revoke_project(owner, seen, &project).unwrap();
        }
    }
}

/// What the person does to mend what `done` took away: the assistant is brought back, the Project is allowed again. Another model is nothing to mend: it is what the assistant is now.
fn mended(rig: &Rig, what: Change) {
    let owner = &rig.world.owner;
    let seen = rig.world.people.read().get(owner).unwrap().revision;
    match what {
        Change::PutAway => rig.world.people.restore(owner, seen, None).unwrap(),
        Change::Withdrawn => {
            rig.world.people.allow_folder(owner, seen, &rig.world.root).unwrap();
        }
        Change::Retuned | Change::Reworded => {}
    }
}

/// The model that the assistant works with once `what` is done.
fn model_after(what: Change) -> &'static str {
    if matches!(what, Change::Retuned) { "gpt-next" } else { "gpt-test" }
}

/// The moment at which a door does something else.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    /// Right after it first says who would run: after the driver compared that with what the rule was switched on for.
    AfterLook,
    /// Right before it hands the run out: after every look of the driver, and before the task is written.
    BeforeLaunch,
}

/// A door that does something else once, at `at`, and is the real one for the rest: what a person does between the moment the driver compared what the rule would run as with what it was switched on
/// for, or its last look, and the moment the run is handed out.
struct Meanwhile<'a, F> {
    door: &'a dyn Door,
    at: At,
    then: Mutex<Option<F>>,
}

impl<F: FnOnce() + Send> Meanwhile<'_, F> {
    fn reach(&self, now: At) {
        if self.at != now {
            return;
        }
        let then = self.then.lock().unwrap().take();
        if let Some(then) = then {
            then();
        }
    }
}

impl<F: FnOnce() + Send> Door for Meanwhile<'_, F> {
    fn place(&self, trigger: &Trigger) -> Result<(), Barred> {
        self.door.place(trigger)
    }

    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred> {
        let said = self.door.stand(trigger);
        self.reach(At::AfterLook);
        said
    }

    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched {
        self.reach(At::BeforeLaunch);
        self.door.launch(trigger, shot)
    }
}

/// What `act` does with a driver whose door does `then` once, at `at`, and is the real one for the rest.
fn meanwhile<T>(rig: &Rig, at: At, then: impl FnOnce() + Send, act: impl FnOnce(&Driver<'_>) -> T) -> T {
    let dispatcher = Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &rig.agents, "run-test").granting(&rig.grants).metered(&rig.budget);
    let here = Here { facts: rig.world.facts(), account: &rig.account, config: &rig.config };
    let door = TaskDoor { dispatcher: &dispatcher, here };
    let hooked = Meanwhile { door: &door, at, then: Mutex::new(Some(then)) };
    let driver = Driver::new(&rig.world.triggers, &rig.world.tasks, &hooked, &rig.sight, &rig.costs, Caps::default());
    act(&driver)
}

/// One step of a program, with `then` done after the first look at who would run and before the run is handed out.
fn stepped_afterwards(rig: &Rig, now: i64, then: impl FnOnce() + Send) -> Stepped {
    meanwhile(rig, At::AfterLook, then, |driver| driver.step(now))
}

/// One step of a program, with `then` done after every look at who would run and right before the task for the run is written.
fn stepped_before_launch(rig: &Rig, now: i64, then: impl FnOnce() + Send) -> Stepped {
    meanwhile(rig, At::BeforeLaunch, then, |driver| driver.step(now))
}

/// The tasks that the task layer holds for the moment `n` of the rule, newest last: one at most, as a moment is one run.
fn tasks_of(rig: &Rig, id: &TriggerId, n: u64) -> Vec<Operation> {
    let press = press_of(id, n);
    rig.world.tasks.read().all().iter().filter(|task| task.press == press).cloned().collect()
}

/// What happens after a run was refused for a change of the assistant, `refused` being the line of that refusal: the rule stays paused however long it is waited and whatever is mended meanwhile,
/// and only a person's yes takes it as it is now. The next moment is then run once, as the assistant is then, and the moment that was refused is not run again.
fn goes_on_by_a_yes(rig: &Rig, id: &TriggerId, what: Change, refused: u64) {
    let (asked, tasks) = (rig.agents.asked(), rig.world.tasks.read().all().len());
    assert!(stepped(rig, T0 + HOUR + 10).woke.is_empty(), "{what:?}: a paused rule runs nothing by itself");
    mended(rig, what);
    assert!(stepped(rig, T0 + HOUR + 30).woke.is_empty(), "{what:?}: what is mended is no yes");
    assert!(matches!(rig.book().get(id).unwrap().state, State::Paused { .. }), "{what:?}: still paused");
    rig.run(|process| process.driver.resume(id, T0 + HOUR + 40)).unwrap();
    // The hour starts at Resume, not at the previous deadline.
    let next = T0 + HOUR + 40 + HOUR;
    assert!(stepped(rig, next - 1).woke.is_empty(), "{what:?}: no early run");
    let step = stepped(rig, next);
    assert_eq!(started(&step), vec![refused + 1], "{what:?}: {step:?}");
    assert_eq!((rig.agents.asked(), rig.world.tasks.read().all().len()), (asked + 1, tasks + 1), "{what:?}: one run, and one task for it");
    let kept = rig.book().get(id).unwrap().clone();
    assert!(kept.is_enabled(), "{what:?}: on again");
    assert_eq!(kept.approved.as_ref().and_then(|stand| stand.model.as_deref()), Some(model_after(what)), "{what:?}: the yes is for what the assistant is now");
    assert_eq!(rig.task(&rig.task_of(id, refused + 1)).executor.model.as_deref(), Some(model_after(what)), "{what:?}: and the run is as it");
    assert_eq!(rig.book().receipts_of(id).count(), 3, "{what:?}: the trial, the moment that was refused and the run: one line each");
}

#[test]
fn an_assistant_changed_after_the_moment_of_its_rule_was_taken_is_not_run_as_what_it_is_then_and_goes_on_by_a_yes() {
    for (what, skip, pause) in [(Change::Retuned, Skip::Changed, Pause::Changed), (Change::PutAway, Skip::Scope, Pause::Scope), (Change::Withdrawn, Skip::Scope, Pause::Scope)] {
        let rig = Rig::new(&format!("changed-after-{what:?}"));
        let id = armed(&rig);
        let (asked, checks, tasks) = (rig.agents.asked(), rig.grants.checks(), rig.world.tasks.read().all().len());
        let step = stepped_afterwards(&rig, T0 + HOUR + 2, || done(&rig, &id, what));
        let [(_, Woke::Refused { n: Some(2), barred })] = step.woke.as_slice() else { panic!("{what:?}: {step:?}") };
        match (what, barred) {
            (Change::Retuned, Barred::Changed(words)) => assert!(words.contains(Stand::AGENT), "it says what changed: {words}"),
            (Change::PutAway | Change::Withdrawn, Barred::Scope(_)) => {}
            other => panic!("{what:?}: {other:?}"),
        }
        let line = rig.receipt(&id, 2);
        assert_eq!((line.stage, line.skip, line.task.is_some(), line.native.is_some()), (Stage::Skipped, Some(skip), false, false), "{what:?}: the place is given back, with no task or Thread");
        let state = rig.book().get(&id).unwrap().state.clone();
        assert!(matches!(state, State::Paused { why, .. } if why == pause), "{what:?}: {state:?}");
        assert_eq!((rig.agents.asked(), rig.grants.checks(), rig.world.tasks.read().all().len()), (asked, checks, tasks), "{what:?}: no model was asked and no task or yes was made");
        goes_on_by_a_yes(&rig, &id, what, 2);
    }
}

#[test]
fn an_assistant_changed_after_the_last_look_and_before_the_task_is_written_is_not_run_as_what_it_is_then_and_no_task_is_left_to_say_yes_to() {
    for (what, skip, pause) in [(Change::Retuned, Skip::Changed, Pause::Changed), (Change::PutAway, Skip::Scope, Pause::Scope), (Change::Withdrawn, Skip::Scope, Pause::Scope)] {
        let rig = Rig::new(&format!("changed-at-launch-{what:?}"));
        let id = armed(&rig);
        let (asked, checks) = (rig.agents.asked(), rig.grants.checks());
        let step = stepped_before_launch(&rig, T0 + HOUR + 2, || done(&rig, &id, what));
        let [(_, Woke::Refused { n: Some(2), barred })] = step.woke.as_slice() else { panic!("{what:?}: {step:?}") };
        match (what, barred) {
            (Change::Retuned, Barred::Changed(words)) => assert!(words.contains(Stand::AGENT), "it says what changed: {words}"),
            (Change::PutAway | Change::Withdrawn, Barred::Scope(_)) => {}
            other => panic!("{what:?}: {other:?}"),
        }
        let line = rig.receipt(&id, 2);
        assert_eq!((line.stage, line.skip, line.task.is_some(), line.native.is_some()), (Stage::Skipped, Some(skip), false, false), "{what:?}: the place is given back, with no task or Thread");
        let state = rig.book().get(&id).unwrap().state.clone();
        assert!(matches!(state, State::Paused { why, .. } if why == pause), "{what:?}: {state:?}");
        // The task layer writes the task as the assistant is at that moment, which is the one task that must not stand: it is ended before anything is said yes to, and nothing can be started from it.
        let written = tasks_of(&rig, &id, 2);
        match what {
            Change::Retuned => {
                let [task] = written.as_slice() else { panic!("{what:?}: {written:?}") };
                assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "{what:?}: taken back");
                assert_eq!(task.executor.model.as_deref(), Some("gpt-next"), "{what:?}: it was written as the assistant is then, and not run");
            }
            _ => assert!(written.is_empty(), "{what:?}: an assistant that cannot be asked has no task written: {written:?}"),
        }
        assert_eq!((rig.agents.asked(), rig.grants.checks()), (asked, checks), "{what:?}: no model was asked and no yes was made");
        goes_on_by_a_yes(&rig, &id, what, 2);
        assert_eq!(tasks_of(&rig, &id, 2), written, "{what:?}: the moment that was refused is made no task again, by the yes or by waiting");
    }
}

#[test]
fn an_assistant_given_another_model_before_the_moment_of_its_rule_is_taken_is_refused_before_a_place_is_taken_and_goes_on_by_a_yes() {
    let rig = Rig::new("changed-before");
    let id = armed(&rig);
    let (asked, tasks) = (rig.agents.asked(), rig.world.tasks.read().all().len());
    done(&rig, &id, Change::Retuned);
    let step = stepped(&rig, T0 + HOUR + 2);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { n: None, barred: Barred::Changed(_) })]), "{step:?}");
    let line = rig.receipt(&id, 2);
    assert_eq!((line.stage, line.skip, line.task.is_some()), (Stage::Skipped, Some(Skip::Changed), false), "one line says that the moment was left");
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Changed, .. }));
    assert_eq!((rig.agents.asked(), rig.world.tasks.read().all().len()), (asked, tasks), "no model was asked and no task was made");
    goes_on_by_a_yes(&rig, &id, Change::Retuned, 2);
}

#[test]
fn a_change_of_the_role_of_the_assistant_after_the_moment_of_its_rule_was_taken_is_no_change_of_who_runs_and_holds_nothing() {
    for (tag, at) in [("changed-role-after-look", At::AfterLook), ("changed-role-at-launch", At::BeforeLaunch)] {
        let rig = Rig::new(tag);
        let id = armed(&rig);
        let approved = rig.book().get(&id).unwrap().approved.clone();
        let step = meanwhile(&rig, at, || done(&rig, &id, Change::Reworded), |driver| driver.step(T0 + HOUR + 2));
        assert_eq!(started(&step), vec![2], "{tag}: {step:?}");
        let kept = rig.book().get(&id).unwrap().clone();
        assert_eq!((kept.is_enabled(), kept.approved), (true, approved), "{tag}: still on, for what it was switched on for");
        assert_eq!(rig.agents.asked(), 2, "{tag}: the trial and the run");
    }
}

#[test]
fn a_check_by_hand_after_the_assistant_was_given_another_model_is_the_persons_own_run_as_it_is_now() {
    let rig = Rig::new("changed-by-hand");
    let id = armed(&rig);
    done(&rig, &id, Change::Retuned);
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + 20)).unwrap();
    assert_eq!(woke, Woke::Started { n: 2 }, "a person asks for it, and nothing holds it");
    assert_eq!(rig.task(&rig.task_of(&id, 2)).executor.model.as_deref(), Some("gpt-next"), "it runs as the assistant is now");
    assert!(rig.book().get(&id).unwrap().is_enabled());
}

#[test]
fn a_check_by_hand_is_not_held_to_what_the_rule_was_switched_on_for_when_the_assistant_changes_as_the_task_is_written() {
    let rig = Rig::new("changed-by-hand-at-launch");
    let id = armed(&rig);
    let woke = meanwhile(&rig, At::BeforeLaunch, || done(&rig, &id, Change::Retuned), |driver| driver.run_now(&id, Cause::Manual, T0 + 20)).unwrap();
    assert_eq!(woke, Woke::Started { n: 2 }, "a person asks for it, and nothing holds it");
    assert_eq!(rig.task(&rig.task_of(&id, 2)).executor.model.as_deref(), Some("gpt-next"), "it runs as the assistant is when the task is written");
    assert!(rig.book().get(&id).unwrap().is_enabled(), "the rule is as it was");
}

#[test]
fn a_check_by_hand_while_the_rule_is_paused_for_a_change_runs_as_the_assistant_is_now_and_leaves_the_rule_paused() {
    let rig = Rig::new("changed-paused-by-hand");
    let id = armed(&rig);
    done(&rig, &id, Change::Retuned);
    let step = stepped(&rig, T0 + HOUR + 2);
    assert!(matches!(step.woke.as_slice(), [(_, Woke::Refused { n: None, barred: Barred::Changed(_) })]), "{step:?}");
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Changed, .. }), "paused for the change");
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + HOUR + 20)).unwrap();
    assert_eq!(woke, Woke::Started { n: 3 }, "a person asks for it, and a paused rule does not hold it");
    assert_eq!(rig.task(&rig.task_of(&id, 3)).executor.model.as_deref(), Some("gpt-next"), "it runs as the assistant is now");
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Changed, .. }), "a check is no yes: the rule stays paused");
    assert!(stepped(&rig, T0 + 2 * HOUR + 10).woke.is_empty(), "and runs nothing by itself");
}
