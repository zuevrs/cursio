//! A handoff that waits for a yes, or was said yes to and not started, when what it was made for changes under it: the Project is taken back and allowed again, there are fewer places to work in, the agent
//! that does the work is another, the Project goes in the middle of a start, or a day goes by with no answer. Nothing that was given before goes on, only a yes to a preview that is made afterwards hands
//! anything over, and it does so once; and a task whose yes has ended does not stay behind asking for one. Over the same stand-in doors as `handoffs_tests`: no agent is begun, and the clocks are set by
//! the test.

use super::handoffs::Handoffs;
use super::ledger::Grants;
use super::record::{GRANT_LIFE, State, Why};
use super::refusal::Refused;
use super::rig::{Rig, Wants, offered, say_yes, thread_of, work};
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::ports::{Spend, Unmetered};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::boundary;
use crate::assistants::id::AssistantId;
use crate::assistants::lifecycle::Edit;
use crate::assistants::record::{Draft, Scope, Seat};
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
fn restart_clears_pending_and_approved_handoffs_from_the_previous_allowance() {
    let rig = Rig::new("restart-reallow");
    let door = rig.door("before");
    let pending = offered(&rig, &door, "pending");
    let approved = offered(&rig, &door, "approved");
    say_yes(&rig, &door, &approved).unwrap();
    // Reconfirming the same folder advances its allowance without
    // changing the assistant's role, project list or withdrawal history.
    let people = People::at(crate::assistants::file::place_in(&rig.world.top.join("people"))).with_clock(|| 2_000);
    people.allow_folder(&rig.world.owner, rig.assistant().revision, &rig.world.root).unwrap();
    let stores = later(&rig, || 3_000);
    let next = stores.door(&rig, "after");
    next.restore();
    assert!(next.pending().is_empty());
    for old in [&pending, &approved] {
        assert!(matches!(next.grant_of(&old.operation).unwrap().state, State::Revoked { why: Why::Project, .. }));
        assert_eq!(work(&rig, &old.operation).outcome, Some(Outcome::Withdrawn));
        assert!(say_yes(&rig, &next, old).is_err());
        assert!(next.start(&old.operation, &rig.here()).is_err());
    }
    let fresh = Wants::read(&rig, "retry").offer(&rig, &next).unwrap();
    assert!(next.start(&fresh.operation, &rig.here()).is_err());
    assert!(rig.agents.seen().is_empty());
    say_yes(&rig, &next, &fresh).unwrap();
    thread_of(next.start(&fresh.operation, &rig.here()));
    assert_eq!(rig.agents.seen().len(), 1);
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

/// A day and a second after the clocks of the rig stood still: what asked for a yes then has run out.
fn a_day_on() -> u64 {
    1_000 + GRANT_LIFE + 1
}

/// The assistant `Bo`, made as `Reviewer` is and allowed in the same Project.
fn make_bo(rig: &Rig) -> AssistantId {
    let draft = Draft {
        name: "Bo".into(),
        role: "reviews diffs too".into(),
        scope: Scope::Personal,
        host: String::new(),
        talks: Seat { agent: "claude".into(), model: None },
        works: Some(Seat { agent: "codex".into(), model: Some("gpt-test".into()) }),
        allowed: vec![boundary::grant("", &rig.world.root, 1).unwrap()],
    };
    rig.world.people.create(draft).unwrap()
}

#[test]
fn a_preview_that_nobody_answered_for_a_day_is_taken_back_with_its_task_and_asked_again_as_a_new_one() {
    let rig = Rig::new("preview-day");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Proposed);

    // The window was closed over the day and is opened again: what it looks at first writes the file, and what ran out goes in that write.
    let after = later(&rig, a_day_on);
    let door = after.door(&rig, "run-b");
    assert_eq!(door.refresh(), 0, "nobody took anything back: it ran out");
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Lapsed { .. }));
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "no task is left asking for a yes that nobody can say: {task:?}");
    assert!(door.pending().is_empty(), "and nothing waits for a person");
    assert!(say_yes(&rig, &door, &offer).is_err());
    assert_eq!(rig.agents.threads(), 0);

    // A second look has nothing more to do, and what is asked again is a task of its own.
    assert_eq!(door.refresh(), 0);
    let again = Wants::read(&rig, "press-2").offer(&rig, &door).expect("asked again");
    assert_ne!(again.operation, offer.operation);
    assert_eq!(work(&rig, &again.operation).phase, Phase::Proposed);
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Ended);
}

#[test]
fn a_preview_of_an_assistant_that_was_changed_is_taken_back_with_its_task_when_the_doors_look() {
    let rig = Rig::new("preview-changed");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    let seat = Seat { agent: "claude".into(), model: None };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, Edit { role: None, talks: None, works: Some(Some(seat)) }).unwrap();

    assert_eq!(door.refresh(), 1);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Revoked { why: Why::Owner, .. }));
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the request is not left asking for a preview that is gone: {task:?}");
    assert!(door.pending().is_empty());
    assert!(say_yes(&rig, &door, &offer).is_err());
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn a_yes_that_was_not_used_for_a_day_takes_the_task_that_was_ready_under_it_with_it() {
    let rig = Rig::new("yes-day");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Waiting);

    let after = later(&rig, a_day_on);
    let door = after.door(&rig, "run-b");
    assert!(door.start(&offer.operation, &rig.here()).is_err(), "a yes that ran out hands nothing over");
    door.refresh();
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Lapsed { .. }));
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "{task:?}");
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn work_that_runs_is_not_reached_by_a_day_that_passes() {
    let rig = Rig::new("running-day");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    thread_of(door.start(&offer.operation, &rig.here()));

    let after = later(&rig, a_day_on);
    let door = after.door(&rig, "run-b");
    assert_eq!(door.refresh(), 0);
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Running);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Started { .. }));
    assert_eq!(rig.agents.threads(), 1, "and nothing is begun again");
}

#[test]
fn after_a_restart_each_of_two_assistants_keeps_what_still_holds_and_only_what_ran_out_goes() {
    let rig = Rig::new("ada-and-bo");
    let bo = make_bo(&rig);
    let door = rig.door("run-a");
    let ada_asks = offered(&rig, &door, "press-ada");

    // Bo asks an hour later, from a Thread of its own: one request is said yes to and begun, and one waits for its yes.
    let hour = later(&rig, || 4_600);
    let door_bo = hour.door(&rig, "run-a");
    let bo_wants = |press: &str| Wants { caller: rig.parent("parent-bo"), ..Wants::read(&rig, press) };
    let running = bo_wants("press-bo-1").offer_in(&door_bo, &bo, &rig.here()).expect("Bo asks");
    say_yes(&rig, &door_bo, &running).unwrap();
    thread_of(door_bo.start(&running.operation, &rig.here()));
    let waiting = bo_wants("press-bo-2").offer_in(&door_bo, &bo, &rig.here()).expect("Bo asks again");

    // The window is closed for a day and opened again as another run: it settles what a run that was cut short left, and looks at what holds.
    let restarted = later(&rig, a_day_on);
    let door = restarted.door(&rig, "run-b");
    assert_eq!(door.restore(), 0, "nothing was cut short");
    assert_eq!(door.refresh(), 0, "nobody took anything back");

    assert!(matches!(door.grant_of(&ada_asks.operation).unwrap().state, State::Lapsed { .. }), "what asked for a day ran out");
    let ada = work(&rig, &ada_asks.operation);
    assert_eq!((ada.phase, ada.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "and its task goes with it: {ada:?}");
    assert!(matches!(door.grant_of(&waiting.operation).unwrap().state, State::Offered), "Bo's request is an hour younger and still asks");
    assert_eq!(work(&rig, &waiting.operation).phase, Phase::Proposed);
    assert_eq!(work(&rig, &running.operation).phase, Phase::Running, "Bo's work goes on");
    assert_eq!(rig.agents.threads(), 1, "and nothing was begun again");
    assert_eq!(door.pending().len(), 1, "one request is left for a person to answer");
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

#[test]
fn a_new_project_allowance_requires_a_new_rule_and_a_persons_approval() {
    let rig = Rig::new("reallow-rule");
    let door = rig.door("run-a");
    let first = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &first).unwrap();
    let bounds = super::book::Bounds { uses: 2, seconds: 3_600 };
    let old = door.remember(&first.grant, bounds).unwrap();
    let reserved = offered(&rig, &door, "before-withdrawal");
    assert_eq!(reserved.by_rule, Some(old.clone()));
    taken_back_and_allowed_again(&rig, || 2_000);

    let after = later(&rig, || 3_000);
    let door = after.door(&rig, "run-b");
    assert!(door.remember(&first.grant, bounds).is_err());
    let fresh = offered(&rig, &door, "press-2");
    assert!(fresh.by_rule.is_none());
    assert_eq!(door.inspect(&old).unwrap().used, 1);
    assert_eq!(work(&rig, &reserved.operation).outcome, Some(Outcome::Withdrawn));
    assert!(door.start(&reserved.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
    say_yes(&rig, &door, &fresh).unwrap();
    let new = door.remember(&fresh.grant, bounds).unwrap();
    assert_ne!(old, new);
    assert_eq!(offered(&rig, &door, "press-3").by_rule, Some(new));
}

#[test]
fn the_same_saved_digest_cannot_cover_a_changed_recipient_folder_or_access() {
    let rig = Rig::new("scope-recheck");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let grant = door.grant_of(&offer.operation).unwrap();
    let task = work(&rig, &offer.operation);
    assert!(grant.covers(&task, grant.made).is_ok());
    let mut moved = task.clone();
    moved.folder.push_str("/src");
    assert!(grant.covers(&moved, grant.made).is_err());
    let mut redirected = task.clone();
    redirected.owner = make_bo(&rig);
    assert!(grant.covers(&redirected, grant.made).is_err());
    let mut wider = task;
    wider.access = crate::assistant_tasks::record::Access::Edit;
    assert!(grant.covers(&wider, grant.made).is_err());
}
