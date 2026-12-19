//! A handoff that waits for a yes, or was said yes to and not started, when what it was made for changes under it: the Project is taken back and allowed again, there are fewer places to work in, the agent
//! that does the work is another, or the Project goes in the middle of a start. Nothing that was given before goes on, only a yes to a preview that is made afterwards hands anything over, and it does so
//! once. Over the same stand-in doors as `handoffs_tests`: no agent is begun, and the clocks are set by the test.

use super::handoffs::Handoffs;
use super::ledger::Grants;
use super::record::{State, Why};
use super::refusal::Refused;
use super::rig::{Rig, Wants, offered, say_yes, thread_of, work};
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::ports::{Spend, Unmetered};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::lifecycle::Edit;
use crate::assistants::record::Seat;
use crate::assistants::store::Store as People;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The Project of the assistant taken back and allowed again at the moment `at`, by another handle on the file of the assistants whose clock stands there. Nothing asks the doors of a handoff in between,
/// as it is when the change was made out of the reach of this window, or the window was cut short before it looked.
fn taken_back_and_allowed_again(rig: &Rig, at: fn() -> u64) {
    let people = People::at(crate::assistants::file::place_in(&rig.world.top.join("people"))).with_clock(at);
    let project = rig.assistant().allowed[0].project.clone();
    people.revoke_project(&rig.world.owner, rig.assistant().revision, &project).unwrap();
    people.allow_folder(&rig.world.owner, rig.assistant().revision, &rig.world.root).unwrap();
}

/// The stores of the tasks and of the yes's, read at a later moment than the rig's own: what is asked from here on is made after the Project was allowed again.
struct Later {
    tasks: Tasks,
    grants: Grants,
}

fn later(rig: &Rig, at: fn() -> u64) -> Later {
    Later {
        tasks: Tasks::at(crate::assistant_tasks::file::place_in(&rig.world.top.join("tasks"))).with_clock(at),
        grants: Grants::at(super::file::place_in(&rig.world.top.join("grants"))).with_clock(at),
    }
}

impl Later {
    fn door<'a>(&'a self, rig: &'a Rig, run: &'a str) -> Handoffs<'a> {
        Handoffs {
            tasks: &self.tasks,
            people: &rig.world.people,
            grants: &self.grants,
            confinement: &rig.held,
            starter: &rig.agents,
            finder: &rig.agents,
            spend: &Unmetered,
            limits: Limits::default(),
            run,
        }
    }
}

#[test]
fn a_project_taken_back_and_allowed_again_gives_back_no_yes_that_was_given_before() {
    let rig = Rig::new("reallow-yes");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Waiting);

    taken_back_and_allowed_again(&rig, || 2_000);

    let refused = door.start(&offer.operation, &rig.here());
    assert!(refused.is_err(), "a yes that was given in an allowance that was taken back is not given back by a new one: {refused:?}");
    assert_eq!(rig.agents.threads(), 0, "nothing was handed over");
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Given), "the yes was refused, not used up");

    // Asked again, as it stands now, it is a preview of its own, one yes and one Thread; the old yes stays no yes.
    let after = later(&rig, || 3_000);
    let door = after.door(&rig, "run-a");
    let again = Wants::read(&rig, "press-2").offer(&rig, &door).expect("asked again");
    assert_ne!(again.operation, offer.operation);
    say_yes(&rig, &door, &again).unwrap();
    thread_of(door.start(&again.operation, &rig.here()));
    assert!(door.start(&offer.operation, &rig.here()).is_err(), "the old yes still hands nothing over");
    let seen = rig.agents.seen();
    assert_eq!(seen.len(), 1, "one Thread, for the new yes");
    assert_eq!(seen[0].id, again.operation);
}

#[test]
fn a_preview_that_waited_when_the_project_was_taken_back_and_allowed_again_is_made_again_before_any_yes() {
    let rig = Rig::new("reallow-preview");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");

    taken_back_and_allowed_again(&rig, || 2_000);

    assert_eq!(say_yes(&rig, &door, &offer).unwrap_err(), Refused::Standing, "a person looks again at what was made before the new allowance");
    assert_eq!(rig.agents.threads(), 0);
    assert!(door.start(&offer.operation, &rig.here()).is_err(), "and a start is no way round that");

    // What the window does with a preview that does not hold: it is said no to, and made again as the press `press-1~1`.
    door.decline(&offer.operation).unwrap();
    let after = later(&rig, || 3_000);
    let door = after.door(&rig, "run-a");
    let fresh = Wants::read(&rig, "press-1~1").offer(&rig, &door).expect("made again");
    assert_ne!(fresh.operation, offer.operation);
    say_yes(&rig, &door, &fresh).unwrap();
    thread_of(door.start(&fresh.operation, &rig.here()));
    assert!(say_yes(&rig, &door, &offer).is_err(), "the first preview is no yes any more");
    assert_eq!(rig.agents.threads(), 1, "one Thread, for the preview that was made again");
}

#[test]
fn a_preview_that_was_said_no_to_is_not_given_back_by_a_project_that_comes_back() {
    let rig = Rig::new("reallow-declined");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    door.decline(&offer.operation).unwrap();

    taken_back_and_allowed_again(&rig, || 2_000);

    assert!(say_yes(&rig, &door, &offer).is_err(), "a late yes to what was said no to is no yes");
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the task stays taken back");
}

#[test]
fn fewer_places_to_work_in_ask_again_and_the_yes_to_the_new_preview_hands_over_once() {
    let rig = Rig::new("narrower");
    let second = rig.world.top.join("second");
    std::fs::create_dir_all(&second).unwrap();
    let second = crate::os_fs::canonical(&second).unwrap();
    let wider = rig.world.people.allow_folder(&rig.world.owner, rig.assistant().revision, &second).unwrap();
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");

    rig.world.people.revoke_project(&rig.world.owner, rig.assistant().revision, &wider.project).unwrap();

    assert_eq!(say_yes(&rig, &door, &offer).unwrap_err(), Refused::Standing, "the places that the assistant may work in are not what they were");
    assert_eq!(rig.agents.threads(), 0);
    assert!(door.start(&offer.operation, &rig.here()).is_err());

    // Asked about again, as it is now, it is the same task with a yes of its own, and the old yes is no yes.
    let again = offered(&rig, &door, "press-1");
    assert_eq!(again.operation, offer.operation);
    assert_ne!(again.grant, offer.grant);
    say_yes(&rig, &door, &again).unwrap();
    thread_of(door.start(&again.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1, "one Thread");
}

#[test]
fn an_agent_that_does_the_work_that_is_another_after_the_yes_gets_no_start_and_the_task_goes_with_the_yes() {
    let rig = Rig::new("executor-after-yes");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let seat = Seat { agent: "claude".into(), model: None };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, Edit { role: None, talks: None, works: Some(Some(seat)) }).unwrap();

    assert!(door.start(&offer.operation, &rig.here()).is_err(), "the yes was given to work with another agent");
    assert_eq!(rig.agents.threads(), 0);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Given), "and it was not used up by the refusal");

    // What was said yes to is taken back when the doors look at what no longer holds, and the task that waited for it with it.
    assert_eq!(door.refresh(), 1);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Revoked { why: Why::Owner, .. }));
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
}

/// A budget that is looked at twice in the making of a start (before the try is marked, and once more before the Thread is begun) and that finds the Project taken back the second time: what a person
/// does in the middle of a start.
struct Overtaken<'a> {
    rig: &'a Rig,
    looks: AtomicUsize,
}

impl Spend for Overtaken<'_> {
    fn over(&self, _folder: &Path) -> Option<String> {
        if self.looks.fetch_add(1, Ordering::SeqCst) == 1 {
            let project = self.rig.assistant().allowed[0].project.clone();
            self.rig.world.people.revoke_project(&self.rig.world.owner, self.rig.assistant().revision, &project).unwrap();
            // What the window does when a Project is taken back in the sheet: a task that is being tried is not reached by it.
            self.rig.door("run-a").withdraw_lost();
        }
        None
    }
}

#[test]
fn a_start_that_a_withdrawal_overtakes_begins_nothing_and_leaves_no_task_looking_ready() {
    let rig = Rig::new("overtaken");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();

    let meter = Overtaken { rig: &rig, looks: AtomicUsize::new(0) };
    let metered = Handoffs { spend: &meter, ..rig.door("run-a") };
    assert!(metered.start(&offer.operation, &rig.here()).is_err(), "the Project went while the start was being made");

    assert_eq!(rig.agents.threads(), 0, "nothing was handed over");
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Revoked { why: Why::Project, .. }), "no yes stands for it");
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "and no task waits for it: {task:?}");
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
}
