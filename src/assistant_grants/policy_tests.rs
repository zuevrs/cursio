//! What a handoff must never do, tried the way it would go wrong: reach the Thread that gave it the work, be handed on, leak into a project that was not named, go twice at one moment, start under a
//! yes that is stale or that nobody gave, or lose its place in a restart. Over the same rig as the door itself.

use super::confine::Unconfined;
use super::guard::GuardedStarter;
use super::handoffs::Handoffs;
use super::ledger::Grants;
use super::record::{State, Why};
use super::refusal::Refused;
use super::rig::{ACCOUNT, Agents, Reply, Rig, Wants, digest, offered, say_yes, thread_of, work};
use super::scope::Action;
use crate::assistant_tasks::Fault;
use crate::assistant_tasks::deliver::Ending;
use crate::assistant_tasks::dispatch::{Dispatched, Dispatcher};
use crate::assistant_tasks::limits::{Limit, Limits};
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistant_tasks::ports::{Failed, StartRequest, Starter, Unmetered};
use crate::assistant_tasks::record::{Access, Caller, Link};
use crate::assistant_tasks::refusal::Refused as Tasks;
use crate::assistant_tasks::report::End;
use crate::assistants::lifecycle::Edit;
use crate::assistants::record::Seat;
use std::time::Duration;

#[test]
fn an_agent_that_names_the_thread_that_handed_the_work_as_the_new_one_is_not_believed() {
    let rig = Rig::new("own-thread");
    rig.agents.script([Reply::Named("parent-1")]);
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let refused = door.start(&offer.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::Unproven(_))), "{refused}");
    let task = work(&rig, &offer.operation);
    assert!(task.child.is_none(), "the Thread that gave the work is never linked as the one that does it");
    assert_eq!(task.phase, Phase::Uncertain);

    // Nothing is sent again under that yes: a person has to say what became of it.
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.seen().len(), 1);
}

#[test]
fn a_thread_that_belongs_to_one_task_is_not_taken_for_the_thread_of_another() {
    let rig = Rig::new("child-taken");
    rig.agents.script([Reply::Thread, Reply::Named("thread-1")]);
    let door = rig.door("run-a");
    let one = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &one).unwrap();
    assert_eq!(thread_of(door.start(&one.operation, &rig.here())), "thread-1");

    let two = offered(&rig, &door, "press-2");
    say_yes(&rig, &door, &two).unwrap();
    let refused = door.start(&two.operation, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::Unproven(_))), "{refused}");
    assert!(work(&rig, &two.operation).child.is_none());
    assert_eq!(work(&rig, &one.operation).child.as_ref().map(|child| child.native.as_str()), Some("thread-1"));
}

#[test]
fn a_task_does_not_hand_work_on_from_its_own_thread() {
    let rig = Rig::new("no-recursion");
    let door = rig.door("run-a");
    let first = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &first).unwrap();
    let native = thread_of(door.start(&first.operation, &rig.here()));

    // The Thread that does the work asks for work to be handed on, to the same assistant: refused before anything is written down or shown.
    let mut from_the_thread = Wants::read(&rig, "press-2");
    from_the_thread.caller = Caller { host: String::new(), agent: "codex".into(), thread: native, binding: None };
    let refused = from_the_thread.offer(&rig, &door).unwrap_err();
    assert!(matches!(refused, Refused::Task(Tasks::Fault(Fault::Limit(Limit::Recursion)))), "{refused}");
    assert_eq!((rig.world.tasks.read().all().len(), rig.world.grants.read().grants().len()), (1, 1));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn work_for_a_folder_that_is_not_the_assistants_is_refused_and_a_widened_scope_asks_again() {
    let rig = Rig::new("other-project");
    let door = rig.door("run-a");
    let elsewhere = rig.world.top.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let mut other = Wants::read(&rig, "press-0");
    other.folder = elsewhere.clone();
    let refused = other.offer(&rig, &door).unwrap_err();
    assert!(matches!(refused, Refused::People(_)), "{refused}");
    assert!(rig.world.tasks.read().all().is_empty() && rig.world.grants.read().grants().is_empty(), "nothing was written down for it");

    // A yes is for the project it was shown for, and for the assistant as it was: to let the assistant into another folder is to widen it, and that yes is no good after.
    let one = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &one).unwrap();
    rig.world.people.allow_folder(&rig.world.owner, rig.assistant().revision, &elsewhere).unwrap();
    assert!(door.start(&one.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);

    // The other project is handed work on a yes of its own, and the work is done in its own folder.
    other.press = Some("press-2".to_string());
    let two = other.offer(&rig, &door).unwrap();
    assert_ne!(door.grant_of(&one.operation).unwrap().project, door.grant_of(&two.operation).unwrap().project);
    say_yes(&rig, &door, &two).unwrap();
    thread_of(door.start(&two.operation, &rig.here()));
    assert_eq!(rig.agents.seen()[0].folder, elsewhere);
    assert!(door.start(&one.operation, &rig.here()).is_err(), "the yes that was given for the first one was not used by the second");
    assert_eq!(rig.agents.threads(), 1);
}

#[cfg(unix)]
#[test]
fn a_link_in_the_project_to_a_file_outside_it_is_left_out_and_said_so() {
    let rig = Rig::new("link-out");
    let outside = rig.world.top.join("outside.txt");
    std::fs::write(&outside, "not the project's\n").unwrap();
    crate::os_fs::symlink(&outside, rig.world.root.join("src/outside.txt")).unwrap();
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = vec!["src/outside.txt".to_string(), "src/lib.rs".to_string()];
    let preview = wants.offer(&rig, &rig.door("run-a")).unwrap().preview.expect("a preview to show");
    let named: Vec<&str> = preview.files().iter().map(|one| one.path.as_str()).collect();
    assert_eq!(named, ["src/lib.rs"]);
    assert_eq!(preview.omitted().len(), 1);
    assert!(preview.omitted()[0].what.contains("outside.txt"));
    assert!(!preview.brief().contains("outside.txt"));
}

#[test]
fn files_that_cannot_go_along_are_left_out_and_listed_and_the_actions_are_no_wider_than_the_task() {
    let rig = Rig::new("left-out");
    std::fs::write(rig.world.root.join(".env"), "KEPT=out\n").unwrap();
    let mut wants = Wants::read(&rig, "press-1");
    wants.files = ["src/lib.rs", "src/missing.rs", ".env", "../elsewhere.txt"].map(String::from).to_vec();
    let preview = wants.offer(&rig, &rig.door("run-a")).unwrap().preview.expect("a preview to show");
    let named: Vec<&str> = preview.files().iter().map(|one| one.path.as_str()).collect();
    assert_eq!(named, ["src/lib.rs"]);
    assert_eq!(preview.omitted().len(), 3);
    for gone in ["missing.rs", ".env", "elsewhere.txt"] {
        assert!(preview.omitted().iter().any(|one| one.what.contains(gone)), "{gone} is listed as left out");
        assert!(!preview.brief().contains(gone), "{gone} does not ride along");
    }
    assert_eq!(preview.actions().list(), vec![Action::Read]);
    assert!(preview.omitted().iter().all(|one| !one.why.words().is_empty() && !one.why.code().is_empty()), "each thing that is left out has a reason that a person can read");
}

#[test]
fn what_the_thread_is_given_is_the_frame_around_the_brief_and_nothing_else() {
    let rig = Rig::new("first-message");
    let door = rig.door("run-a");
    let mut wants = Wants::read(&rig, "press-1");
    wants.passages = vec![("src/lib.rs".to_string(), "pub fn parse() {}".to_string())];
    wants.files = vec!["src/other.rs".to_string()];
    let offer = wants.offer(&rig, &door).unwrap();
    let preview = offer.preview.clone().expect("a preview to show");
    say_yes(&rig, &door, &offer).unwrap();
    thread_of(door.start(&offer.operation, &rig.here()));
    let expected = crate::handoff::first_prompt("Reviewer", &rig.world.root.to_string_lossy(), crate::handoff::Where::Inline(preview.brief()));
    assert_eq!(rig.agents.seen()[0].first_message, expected);
}

#[test]
fn a_yes_is_no_good_once_the_agent_that_does_the_work_is_another_model() {
    let rig = Rig::new("stale");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let seat = Seat { agent: "codex".into(), model: Some("another-model".into()) };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, Edit { role: None, talks: None, works: Some(Some(seat)) }).unwrap();
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);

    // What waited for its start is taken back and not left looking ready, and the yes says why it ended.
    assert_eq!(door.refresh(), 1);
    assert_eq!(work(&rig, &offer.operation).phase, Phase::Ended);
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Revoked { why: Why::Owner, .. }));
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn two_presses_at_one_moment_start_one_thread_under_one_yes() {
    let rig = Rig::with("press-race", Agents::new().slow(Duration::from_millis(80)));
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let answers: Vec<Result<Dispatched, Refused>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| door.start(&offer.operation, &rig.here()))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    let started = answers.iter().filter(|answer| matches!(answer, Ok(Dispatched::Started { .. }))).count();
    assert_eq!(started, 1, "{answers:?}");
    for answer in &answers {
        let fine = matches!(answer, Ok(Dispatched::Started { .. } | Dispatched::Already { .. }) | Err(Refused::Task(Tasks::Fault(_) | Tasks::Grant(_))));
        assert!(fine, "a press that did not start it is told that it is started or being started: {answer:?}");
    }
    assert_eq!((rig.agents.seen().len(), rig.agents.threads()), (1, 1));
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Started { .. }));
    assert_eq!(work(&rig, &offer.operation).attempt, 1);
}

#[test]
fn two_starts_at_one_moment_under_one_yes_reach_the_agent_once_with_the_same_claim() {
    let rig = Rig::with("guard-race", Agents::new().slow(Duration::from_millis(80)));
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let preview = offer.preview.clone().expect("a preview to show");
    let message = crate::handoff::first_prompt("Reviewer", &rig.world.root.to_string_lossy(), crate::handoff::Where::Inline(preview.brief()));
    let claim = rig.world.tasks.change(|book, now| book.claim_for_guard_test(&offer.operation, "run-a", now)).unwrap();
    let guarded = GuardedStarter { inner: &rig.agents, tasks: &rig.world.tasks, people: &rig.world.people, grants: &rig.world.grants, confinement: &rig.held, run: "run-a" };
    let request = StartRequest {
        id: &offer.operation,
        key: &claim.key,
        host: "",
        account: ACCOUNT,
        agent: "codex",
        model: Some("gpt-test"),
        folder: &rig.world.root,
        access: Access::Read,
        name: "Check the parser",
        first_message: &message,
    };
    let answers: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| guarded.start(&request))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(answers.iter().filter(|answer| answer.is_ok()).count(), 1, "{answers:?}");
    assert!(answers.iter().all(|answer| answer.is_ok() || matches!(answer, Err(Failed::Nothing(_)))), "{answers:?}");
    assert_eq!(rig.agents.seen().len(), 1);

    // A later try under another key is no more welcome: the yes is used.
    let later = StartRequest { key: "key-2", ..request };
    assert!(matches!(guarded.start(&later), Err(Failed::Nothing(_))));
    assert_eq!(rig.agents.seen().len(), 1);
}

#[test]
fn one_press_delivered_at_one_moment_is_one_task_and_one_yes_however_many_windows_say_it() {
    let rig = Rig::new("offer-race");
    let door = rig.door("run-a");
    let offers: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| Wants::read(&rig, "press-1").offer(&rig, &door).unwrap())).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(offers.iter().filter(|one| one.fresh).count(), 1);
    assert!(offers.iter().all(|one| one.operation == offers[0].operation && one.grant == offers[0].grant));
    assert_eq!((rig.world.tasks.read().all().len(), rig.world.grants.read().grants().len()), (1, 1));

    let yeses: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..4).map(|_| scope.spawn(|| say_yes(&rig, &door, &offers[0]))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert!(yeses.iter().all(|one| one.is_ok()), "{yeses:?}");
    assert_eq!(yeses.iter().filter(|one| one.as_ref().is_ok_and(|given| given.fresh)).count(), 1);
    assert_eq!(rig.agents.threads(), 0, "a yes starts nothing");
}

#[test]
fn two_handoffs_with_the_same_words_are_two_tasks_with_a_yes_and_a_thread_each() {
    let rig = Rig::new("twins");
    let door = rig.door("run-a");
    let one = offered(&rig, &door, "press-1");
    let two = offered(&rig, &door, "press-2");
    assert!(one.operation != two.operation && one.grant != two.grant);
    assert_eq!(digest(&one), digest(&two), "the same words are the same preview");

    // A yes to the first is no yes to the second.
    say_yes(&rig, &door, &one).unwrap();
    assert_eq!(door.grant_of(&two.operation).unwrap().state, State::Offered);
    assert!(door.start(&two.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
    let first = thread_of(door.start(&one.operation, &rig.here()));
    assert!(door.start(&two.operation, &rig.here()).is_err(), "the first one's start did not use the second one's yes");
    assert_eq!(rig.agents.threads(), 1);

    say_yes(&rig, &door, &two).unwrap();
    let second = thread_of(door.start(&two.operation, &rig.here()));
    assert_ne!(first, second);
    let seen = rig.agents.seen();
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0].key, seen[1].key);
    assert_eq!((seen[0].id.clone(), seen[1].id.clone()), (one.operation.clone(), two.operation.clone()));
}

#[test]
fn a_run_of_an_automation_that_is_delivered_again_after_a_restart_is_the_same_handoff() {
    let rig = Rig::new("scheduled-twice");
    let first = rig.door("run-a");
    let one = Wants::scheduled(&rig, "nightly", "run-1").offer(&rig, &first).unwrap();
    assert!(one.fresh);

    let grants = Grants::at(rig.world.grants_file()).with_clock(|| 1_000);
    let second = rig.door_on(&grants, "run-b");
    let again = Wants::scheduled(&rig, "nightly", "run-1").offer(&rig, &second).unwrap();
    assert!(!again.fresh && again.operation == one.operation && again.grant == one.grant);

    // The next run of the same Automation says the same words and is a task of its own.
    let next = Wants::scheduled(&rig, "nightly", "run-2").offer(&rig, &second).unwrap();
    assert!(next.fresh && next.operation != one.operation && next.grant != one.grant);
    assert_eq!((rig.world.tasks.read().all().len(), grants.read().grants().len()), (2, 2));
}

#[test]
fn a_restart_keeps_what_waited_and_leaves_a_start_that_was_cut_short_for_a_person() {
    let rig = Rig::new("restart");
    let first_run = rig.door("run-a");
    let one = offered(&rig, &first_run, "press-1");
    let two = offered(&rig, &first_run, "press-2");
    say_yes(&rig, &first_run, &two).unwrap();
    // The run is cut short between taking the yes and having a Thread from the agent.
    rig.world.grants.change(|book, now| book.begin(&two.operation, "key-cut", "run-a", now)).unwrap();

    let grants = Grants::at(rig.world.grants_file()).with_clock(|| 1_000);
    let second_run = rig.door_on(&grants, "run-b");
    assert_eq!(second_run.pending().len(), 1, "the preview that waited still waits");
    assert_eq!(second_run.restore(), 1);
    assert!(matches!(second_run.grant_of(&two.operation).unwrap().state, State::Uncertain { .. }));
    assert!(second_run.start(&two.operation, &rig.here()).is_err(), "what cannot be told is never started again by itself");
    assert_eq!(rig.agents.threads(), 0);
    assert_eq!(second_run.restore(), 0, "a start is settled once");

    // The one that waited is said yes to and started by the next run as if nothing had happened.
    say_yes(&rig, &second_run, &one).unwrap();
    thread_of(second_run.start(&one.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn one_yes_is_one_task_and_one_thread_and_the_end_of_that_thread_is_one_result() {
    let rig = Rig::new("one-result");
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &offer).unwrap();
    let native = thread_of(door.start(&offer.operation, &rig.here()));

    // The end of the Thread is the task's result, and it is told through the tasks' own door: what became of the yes is not asked for to tell it.
    let plain = Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &rig.agents, "run-a");
    let link = Link { host: String::new(), agent: "codex".to_string(), thread: native };
    let end = End { how: Ending::Done, words: "all of it is checked" };
    let first = plain.finished(&link, &end).unwrap();
    assert!(first.fresh && first.id == offer.operation);
    assert!(!plain.finished(&link, &end).unwrap().fresh, "the same end again is the same end");
    let task = work(&rig, &offer.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Done)));

    // The yes stays what it was, used, and nothing starts under it again.
    assert!(matches!(door.grant_of(&offer.operation).unwrap().state, State::Started { .. }));
    assert!(door.start(&offer.operation, &rig.here()).is_err());
    assert_eq!((rig.agents.threads(), rig.world.tasks.read().all().len(), rig.world.grants.read().grants().len()), (1, 1, 1));
}

#[test]
fn nothing_is_handed_over_where_nothing_says_the_agent_can_be_held_and_the_plain_door_covers_nothing() {
    let rig = Rig::new("deny");
    let unheld = Handoffs {
        tasks: &rig.world.tasks,
        people: &rig.world.people,
        grants: &rig.world.grants,
        confinement: &Unconfined,
        starter: &rig.agents,
        finder: &rig.agents,
        spend: &Unmetered,
        limits: Limits::default(),
        run: "run-a",
    };
    let refused = Wants::read(&rig, "press-1").offer(&rig, &unheld).unwrap_err();
    assert!(matches!(refused, Refused::NotHeld(_)), "{refused}");
    assert!(rig.world.tasks.read().all().is_empty() && rig.world.grants.read().grants().is_empty());

    // The tasks' own door, with nobody's grants in its place, covers nothing either, whatever was said yes to at the door that was given them.
    let door = rig.door("run-a");
    let offer = offered(&rig, &door, "press-2");
    let plain = Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &rig.agents, "run-a");
    assert!(plain.approve(&offer.operation, &rig.here()).is_err());
    say_yes(&rig, &door, &offer).unwrap();
    assert!(plain.dispatch(&offer.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
}
