//! The first half of a task's life on a book in memory: written down, said yes to, claimed for a start, and what the start came to. Every rule of what may be done is asked of data alone.

use super::fixtures::{claimed, draft, empty_book, parent, someone};
use super::id::OperationId;
use super::life::Draft;
use super::limits::{Limit, Limits};
use super::phase::{Outcome, Phase, Reason};
use super::record::{Caller, Child, Place};
use super::{Fault, MOST_OPERATIONS};
use crate::assistants::id::AssistantId;

fn child(native: &str) -> Child {
    Child { native: native.into(), started: 20 }
}

fn place() -> Place {
    Place { name: "w".into(), branch: "task/w".into(), path: "/w".into(), cwd: "/w".into(), from: "main".into(), commit: "abc".into() }
}

/// A task that is running in the Thread `native`.
fn running(book: &mut super::book::Book, press: &str, native: &str) -> OperationId {
    let id = claimed(book, press, "run-a");
    book.started(&id, child(native), 20).unwrap();
    id
}

#[test]
fn a_task_is_written_down_in_the_first_place_with_nothing_started() {
    let mut book = empty_book();
    let made = book.propose(draft("press-1"), &Limits::default(), 7).unwrap();
    assert!(made.fresh);
    let one = book.get(&made.id).unwrap();
    assert_eq!((one.phase, one.attempt, one.depth, one.made, one.changed), (Phase::Proposed, 0, 1, 7, 7));
    assert!(one.start.is_none() && one.child.is_none() && one.place.is_none() && one.report.is_none() && one.grant.is_none());
    assert_eq!(one.packet.text.as_deref(), Some("Read src/parser and say whether the error handling is complete."), "the brief is kept as it was previewed");
    assert_eq!(one.digest, one.basis().digest());
    assert!(book.dirty, "there is something to write");
}

#[test]
fn a_second_press_with_the_same_key_finds_the_task_and_adds_nothing() {
    let mut book = empty_book();
    let first = book.propose(draft("press-1"), &Limits::default(), 7).unwrap();
    book.dirty = false;
    let again = book.propose(draft("press-1"), &Limits::default(), 8).unwrap();
    assert_eq!((again.id.clone(), again.fresh), (first.id.clone(), false));
    assert_eq!(book.all().len(), 1);
    assert!(!book.dirty, "nothing was changed, so nothing is written");
    assert_eq!(book.get(&first.id).unwrap().changed, 7);
    let other = book.propose(draft("press-2"), &Limits::default(), 9).unwrap();
    assert!(other.fresh && other.id != first.id && book.all().len() == 2);
}

#[test]
fn the_key_of_a_press_that_comes_with_another_task_is_refused_and_names_the_first() {
    let mut book = empty_book();
    let first = book.propose(draft("press-1"), &Limits::default(), 7).unwrap();
    let other = Draft { packet: "Something else entirely.".into(), ..draft("press-1") };
    assert_eq!(book.propose(other, &Limits::default(), 8), Err(Fault::PressReused(first.id)));
    assert_eq!(book.all().len(), 1);
}

#[test]
fn a_yes_moves_a_task_to_waiting_and_the_same_yes_again_changes_nothing() {
    let mut book = empty_book();
    let id = book.propose(draft("p"), &Limits::default(), 1).unwrap().id;
    book.approve(&id, "grant-1", 2).unwrap();
    let one = book.get(&id).unwrap();
    assert_eq!((one.phase, one.grant.as_deref(), one.changed), (Phase::Waiting, Some("grant-1"), 2));
    book.dirty = false;
    book.approve(&id, "grant-1", 3).unwrap();
    assert!(!book.dirty && book.get(&id).unwrap().changed == 2);
    book.approve(&id, "rule-7", 4).unwrap();
    assert_eq!(book.get(&id).unwrap().grant.as_deref(), Some("rule-7"), "what covers it now is what is kept");
    assert_eq!(book.get(&id).unwrap().phase, Phase::Waiting);
}

#[test]
fn a_yes_to_a_task_that_runs_or_ended_is_refused() {
    let mut book = empty_book();
    let id = running(&mut book, "p", "child-1");
    assert!(matches!(book.approve(&id, "grant-1", 30), Err(Fault::Phase { phase: Phase::Running, .. })));
    let gone = book.propose(draft("q"), &Limits::default(), 1).unwrap().id;
    book.withdraw(&gone, 2).unwrap();
    assert!(matches!(book.approve(&gone, "grant-1", 3), Err(Fault::Phase { phase: Phase::Ended, .. })));
    assert!(matches!(book.approve(&id, "", 4), Err(Fault::Text(_))), "a yes names what covers it");
}

#[test]
fn a_task_that_was_not_started_is_taken_back_once_and_one_that_is_starting_or_running_is_not() {
    let mut book = empty_book();
    let id = book.propose(draft("p"), &Limits::default(), 1).unwrap().id;
    book.withdraw(&id, 2).unwrap();
    let one = book.get(&id).unwrap();
    assert_eq!((one.phase, one.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));
    assert!(one.packet.text.is_none(), "the brief is let go of with the task");
    book.dirty = false;
    book.withdraw(&id, 3).unwrap();
    assert!(!book.dirty, "taken back already");

    let starting = claimed(&mut book, "q", "run-a");
    assert_eq!(book.withdraw(&starting, 40), Err(Fault::Starting { here: false }));
    let working = running(&mut book, "r", "child-1");
    assert!(matches!(book.withdraw(&working, 41), Err(Fault::Phase { phase: Phase::Running, .. })));
}

#[test]
fn of_two_presses_at_one_moment_only_one_gets_the_try_and_the_other_is_told_where_it_stands() {
    let mut book = empty_book();
    let id = claimed(&mut book, "p", "run-a");
    let one = book.get(&id).unwrap();
    let start = one.start.clone().unwrap();
    assert_eq!((one.attempt, start.attempt, start.key.clone(), start.run.as_str()), (1, 1, id.key(1), "run-a"));
    assert_eq!(book.claim(&id, "run-a", &Limits::default(), 13), Err(Fault::Starting { here: true }), "the same run is already making it");
    assert_eq!(book.claim(&id, "run-b", &Limits::default(), 13), Err(Fault::Starting { here: false }), "another run left a mark that nobody here is making");
    assert_eq!(book.get(&id).unwrap().attempt, 1, "neither made another try");
}

#[test]
fn only_a_task_that_is_waiting_is_claimed() {
    let mut book = empty_book();
    let id = book.propose(draft("p"), &Limits::default(), 1).unwrap().id;
    assert!(matches!(book.claim(&id, "run-a", &Limits::default(), 2), Err(Fault::Phase { phase: Phase::Proposed, .. })));
    let unknown = OperationId::fresh(|_| false).unwrap();
    assert_eq!(book.claim(&unknown, "run-a", &Limits::default(), 2), Err(Fault::Unknown(unknown)));
}

#[test]
fn the_caps_of_what_runs_are_looked_at_in_the_claim_and_a_place_that_is_given_up_is_free_again() {
    let mut book = empty_book();
    let tight = Limits { per_thread: 1, per_owner: 2, active: 3, ..Limits::default() };
    let make = |book: &mut super::book::Book, press: &str, thread: &str, owner: &AssistantId| {
        let caller = Caller { thread: thread.into(), ..parent("x") };
        let id = book.propose(Draft { caller, owner: owner.clone(), ..draft(press) }, &Limits { proposed: 99, ..tight }, 1).unwrap().id;
        book.approve(&id, "grant-1", 2).unwrap();
        id
    };
    let (mine, theirs, third) = (someone(), AssistantId::parse(&format!("asst-{:032x}", 2)).unwrap(), AssistantId::parse(&format!("asst-{:032x}", 3)).unwrap());
    let first = make(&mut book, "a", "t1", &mine);
    book.claim(&first, "run-a", &tight, 3).unwrap();
    let same_thread = make(&mut book, "b", "t1", &theirs);
    assert_eq!(book.claim(&same_thread, "run-a", &tight, 4), Err(Fault::Limit(Limit::PerThread { most: 1 })));
    let same_owner = make(&mut book, "c", "t2", &mine);
    book.claim(&same_owner, "run-a", &tight, 5).unwrap();
    let third_of_mine = make(&mut book, "d", "t3", &mine);
    assert_eq!(book.claim(&third_of_mine, "run-a", &tight, 6), Err(Fault::Limit(Limit::PerOwner { most: 2 })));
    let someone_else = make(&mut book, "e", "t4", &theirs);
    book.claim(&someone_else, "run-a", &tight, 7).unwrap();
    let one_too_many = make(&mut book, "f", "t5", &third);
    assert_eq!(book.claim(&one_too_many, "run-a", &tight, 8), Err(Fault::Limit(Limit::Active { most: 3 })));

    book.start_refused(&first, "the agent is not signed in", 9).unwrap();
    book.claim(&one_too_many, "run-a", &tight, 10).unwrap();
    assert_eq!(book.claim(&first, "run-a", &tight, 11), Err(Fault::Limit(Limit::Active { most: 3 })), "the place that was given up is taken by another");
}

#[test]
fn a_start_that_is_proven_ends_the_try_and_lets_go_of_the_brief() {
    let mut book = empty_book();
    let id = claimed(&mut book, "p", "run-a");
    book.started(&id, child("child-1"), 20).unwrap();
    let one = book.get(&id).unwrap();
    assert_eq!((one.phase, one.child.as_ref().map(|child| child.native.as_str())), (Phase::Running, Some("child-1")));
    assert!(one.start.is_none() && one.packet.text.is_none() && one.note.is_none());
    assert_eq!(one.packet.digest, crate::sha256::hex(b"Read src/parser and say whether the error handling is complete."), "what is left of the brief is what it was");
    book.dirty = false;
    book.started(&id, child("child-1"), 21).unwrap();
    assert!(!book.dirty, "the same news twice is one start");
    assert!(matches!(book.started(&id, child("child-2"), 22), Err(Fault::Phase { phase: Phase::Running, .. })), "a task that runs is in the one Thread that it started in");
}

#[test]
fn a_start_is_only_proven_for_a_task_that_was_claimed() {
    let mut book = empty_book();
    let id = book.propose(draft("p"), &Limits::default(), 1).unwrap().id;
    book.approve(&id, "grant-1", 2).unwrap();
    assert_eq!(book.started(&id, child("child-1"), 3), Err(Fault::NotClaimed(id.clone())));
    assert_eq!(book.start_refused(&id, "no", 3), Err(Fault::NotClaimed(id.clone())));
    assert_eq!(book.start_unproven(&id, "no", 3), Err(Fault::NotClaimed(id.clone())));
    assert_eq!(book.placed(&id, place(), 3), Err(Fault::NotClaimed(id.clone())));
    assert_eq!(book.get(&id).unwrap().phase, Phase::Waiting);
}

#[test]
fn a_thread_is_never_the_task_of_its_own_parent_nor_of_two_tasks() {
    let mut book = empty_book();
    let id = claimed(&mut book, "p", "run-a");
    assert_eq!(book.started(&id, child("parent-1"), 20), Err(Fault::OwnThread), "the Thread that handed the task out is not the Thread that does it");
    assert_eq!(book.get(&id).unwrap().phase, Phase::Waiting);
    book.started(&id, child("child-1"), 21).unwrap();
    let other = claimed(&mut book, "q", "run-a");
    assert_eq!(book.started(&other, child("child-1"), 22), Err(Fault::ChildTaken));
    assert_eq!(book.get(&other).unwrap().child, None);
    assert!(matches!(book.started(&other, child(" "), 22), Err(Fault::Text(_))), "a Thread has a name");
}

#[test]
fn a_try_that_started_nothing_goes_on_waiting_with_its_words_and_the_next_try_has_another_key() {
    let mut book = empty_book();
    let id = claimed(&mut book, "p", "run-a");
    book.start_refused(&id, "the agent is\nnot signed in\t\u{1b}[31m", 14).unwrap();
    let one = book.get(&id).unwrap();
    assert_eq!((one.phase, one.attempt), (Phase::Waiting, 1));
    assert!(one.start.is_none());
    assert_eq!(one.note.as_deref(), Some("the agent is not signed in [31m"), "a note is one line of plain words");
    let second = book.claim(&id, "run-a", &Limits::default(), 15).unwrap();
    assert_eq!((second.attempt, second.key.clone()), (2, id.key(2)));
    assert_ne!(second.key, id.key(1));
    assert!(book.get(&id).unwrap().note.is_none(), "a new try begins with no old words");
}

#[test]
fn a_try_that_cannot_be_proven_makes_the_task_not_sure_and_it_is_never_tried_again_by_itself() {
    let mut book = empty_book();
    let id = claimed(&mut book, "p", "run-a");
    book.start_unproven(&id, "the server did not answer", 14).unwrap();
    let one = book.get(&id).unwrap();
    assert_eq!((one.phase, one.reason), (Phase::Uncertain, Some(Reason::StartUnproven)));
    assert!(one.start.is_some(), "the mark stays: its key is what a look for the Thread is made with");
    assert!(matches!(book.claim(&id, "run-b", &Limits::default(), 15), Err(Fault::Phase { phase: Phase::Uncertain, .. })));
    assert!(matches!(book.approve(&id, "grant-1", 15), Err(Fault::Phase { phase: Phase::Uncertain, .. })));
    assert_eq!(book.withdraw(&id, 15), Err(Fault::Starting { here: false }), "it cannot be called not started");
    assert_eq!(book.get(&id).unwrap().attempt, 1);
}

#[test]
fn a_worktree_is_written_down_for_the_try_that_is_marked_and_the_same_one_again_changes_nothing() {
    let mut book = empty_book();
    let id = claimed(&mut book, "p", "run-a");
    book.placed(&id, place(), 13).unwrap();
    assert_eq!(book.get(&id).unwrap().place, Some(place()));
    book.dirty = false;
    book.placed(&id, place(), 14).unwrap();
    assert!(!book.dirty);
}

#[test]
fn a_book_that_is_full_lets_go_of_the_oldest_task_that_is_over_and_never_one_that_is_not() {
    let mut book = empty_book();
    let wide = Limits { proposed: 1_000, hourly: 1_000, ..Limits::default() };
    let ids: Vec<OperationId> = (0..MOST_OPERATIONS).map(|at| book.propose(draft(&format!("p{at}")), &wide, 1).unwrap().id).collect();
    assert_eq!(book.propose(draft("one-more"), &wide, 2), Err(Fault::Full { what: "tasks", most: MOST_OPERATIONS }), "nothing is over, so nothing is let go of");
    assert_eq!(book.all().len(), MOST_OPERATIONS);

    book.withdraw(&ids[5], 99).unwrap();
    book.withdraw(&ids[3], 50).unwrap();
    let made = book.propose(draft("one-more"), &wide, 100).unwrap();
    assert!(made.fresh);
    assert_eq!(book.all().len(), MOST_OPERATIONS);
    assert!(book.get(&ids[3]).is_none(), "the oldest that was over went");
    assert!(book.get(&ids[5]).is_some() && book.get(&ids[4]).is_some(), "the newer one that was over stays, and so does a task that is not over");
}

#[test]
fn a_task_that_still_owes_its_parent_a_result_is_not_let_go_of_to_make_room() {
    use super::record::{Kind, Link, Report};
    let mut book = empty_book();
    let wide = Limits { proposed: 1_000, hourly: 1_000, ..Limits::default() };
    let ids: Vec<OperationId> = (0..MOST_OPERATIONS).map(|at| book.propose(draft(&format!("p{at}")), &wide, 1).unwrap().id).collect();
    book.withdraw(&ids[0], 10).unwrap();
    let at = book.slot(&ids[0]).unwrap();
    book.op_mut(at).report = Some(Report { kind: Kind::Result, text: "x".into(), at: 10, link: Link { host: String::new(), agent: "codex".into(), thread: "c".into() }, cut: false });
    assert_eq!(book.propose(draft("one-more"), &wide, 11), Err(Fault::Full { what: "tasks", most: MOST_OPERATIONS }));
    assert!(book.get(&ids[0]).is_some());
}

#[test]
fn a_task_that_hands_out_work_from_the_thread_of_a_task_is_refused_and_so_is_one_that_goes_too_deep() {
    let mut book = empty_book();
    let first = running(&mut book, "p", "child-1");
    let from_child = |press: &str, thread: &str| Draft { caller: Caller { agent: "codex".into(), thread: thread.into(), ..parent("x") }, ..draft(press) };
    assert_eq!(book.propose(from_child("nested", "child-1"), &Limits::default(), 30), Err(Fault::Limit(Limit::Recursion)), "a task's own Thread hands out nothing");
    assert_eq!(book.all().len(), 1);

    let deeper = Limits { depth: 3, ..Limits::default() };
    let second = book.propose(from_child("two", "child-1"), &deeper, 31).unwrap().id;
    assert_eq!(book.get(&second).unwrap().depth, 2);
    book.approve(&second, "grant-1", 32).unwrap();
    book.claim(&second, "run-a", &deeper, 33).unwrap();
    book.started(&second, child("child-2"), 34).unwrap();
    let third = book.propose(from_child("three", "child-2"), &deeper, 35).unwrap().id;
    assert_eq!(book.get(&third).unwrap().depth, 3);
    book.approve(&third, "grant-1", 36).unwrap();
    book.claim(&third, "run-a", &deeper, 37).unwrap();
    book.started(&third, child("child-3"), 38).unwrap();
    assert_eq!(book.propose(from_child("four", "child-3"), &deeper, 39), Err(Fault::Limit(Limit::Depth { most: 3 })));
    assert!(book.get(&first).is_some());
}

#[test]
fn too_many_tasks_waiting_for_a_yes_are_refused_but_a_press_that_made_one_still_finds_it() {
    let mut book = empty_book();
    let two = Limits { proposed: 2, ..Limits::default() };
    let first = book.propose(draft("a"), &two, 1).unwrap().id;
    book.propose(draft("b"), &two, 1).unwrap();
    assert_eq!(book.propose(draft("c"), &two, 1), Err(Fault::Limit(Limit::Proposed { most: 2 })));
    assert_eq!(book.propose(draft("a"), &two, 2).unwrap().id, first, "a double press finds the task that its first press made");
    book.approve(&first, "grant-1", 3).unwrap();
    assert!(book.propose(draft("c"), &two, 4).unwrap().fresh, "a task that has been said yes to no longer waits for one");
}
