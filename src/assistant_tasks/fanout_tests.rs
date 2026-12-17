//! Work that is handed out cannot go on without end: a Thread is stopped after its share in an hour, what runs at one moment is capped however many presses come at once, what could not start
//! waits and is not lost, and a Thread that a start made is never one that the book knows as a conversation that hands work out, which would close a circle.

use super::Fault;
use super::book::Book;
use super::dispatch::Dispatched;
use super::fakes::{FakeAgents, Rig};
use super::fixtures::{Case, case, draft, empty_book, parent, propose_with};
use super::id::OperationId;
use super::life::Draft;
use super::limits::{Limit, Limits};
use super::phase::Phase;
use super::record::{Caller, Child};
use super::refusal::Refused;
use std::time::Duration;

fn made(native: &str) -> Child {
    Child { native: native.into(), started: 1 }
}

/// A conversation of the agent that does the work (codex), by the name that the agent gave it.
fn conversation(thread: &str) -> Caller {
    Caller { host: String::new(), agent: "codex".into(), thread: thread.into(), binding: None }
}

/// The task `press` handed out by `caller`, said yes to and with a try marked: where a test of what a start makes begins.
fn claimed_by(book: &mut Book, caller: &Caller, press: &str, limits: &Limits, at: u64) -> OperationId {
    let id = book.propose(Draft { caller: caller.clone(), ..draft(press) }, limits, at).unwrap().id;
    book.approve(&id, "grant-1", at).unwrap();
    book.claim(&id, "run-a", limits, at).unwrap();
    id
}

#[test]
fn a_thread_that_hands_out_task_after_task_is_stopped_for_the_hour_and_goes_on_when_it_has_passed() {
    let mut book = empty_book();
    let few = Limits { hourly: 3, proposed: 1_000, ..Limits::default() };
    for at in 0..3 {
        let id = book.propose(draft(&format!("p{at}")), &few, 100 + at).unwrap().id;
        book.withdraw(&id, 110 + at).unwrap();
    }
    assert_eq!(book.propose(draft("p3"), &few, 200), Err(Fault::Limit(Limit::Hourly { most: 3 })), "the tasks that ended count too, or a loop would never be stopped");
    assert!(!book.propose(draft("p1"), &few, 201).unwrap().fresh, "a press that made a task still finds it");
    let other = Draft { caller: parent("parent-2"), ..draft("q0") };
    assert!(book.propose(other, &few, 202).unwrap().fresh, "another Thread has its own share");
    assert_eq!(book.all().len(), 4);

    // The first was handed out at 100: at 3700 the hour has passed for it, and for it only.
    let later = book.propose(draft("p3"), &few, 100 + 3_600).unwrap();
    assert!(later.fresh);
    assert_eq!(book.propose(draft("p4"), &few, 100 + 3_600), Err(Fault::Limit(Limit::Hourly { most: 3 })));
    assert!(Limit::Hourly { most: 3 }.to_string().contains("last hour"));
}

#[test]
fn a_start_that_would_close_a_circle_is_not_taken() {
    let mut book = empty_book();
    let deeper = Limits { depth: 3, ..Limits::default() };
    let root = conversation("root");
    let first = claimed_by(&mut book, &root, "one", &deeper, 1);
    assert_eq!(book.started(&first, made("root"), 2), Err(Fault::OwnThread), "the Thread that handed the task out is not the Thread that does it");
    book.started(&first, made("child-1"), 3).unwrap();

    let second = claimed_by(&mut book, &conversation("child-1"), "two", &deeper, 4);
    assert_eq!(book.get(&second).unwrap().depth, 2);
    for native in ["child-1", "root"] {
        assert_eq!(book.started(&second, made(native), 5), Err(Fault::OwnThread), "{native} is above the task that is being started");
    }
    book.started(&second, made("child-2"), 6).unwrap();

    let third = claimed_by(&mut book, &conversation("child-2"), "three", &deeper, 7);
    assert_eq!(book.get(&third).unwrap().depth, 3);
    for native in ["root", "child-1", "child-2"] {
        assert_eq!(book.started(&third, made(native), 8), Err(Fault::OwnThread), "{native} hands work out already");
    }
    assert_eq!(book.get(&third).unwrap().phase, Phase::Waiting, "a task that was refused its Thread is not started, and is left for a person to look at");
    book.started(&third, made("child-3"), 9).unwrap();
    assert_eq!(book.get(&third).unwrap().phase, Phase::Running);

    let fourth = claimed_by(&mut book, &root, "four", &deeper, 10);
    assert_eq!(book.started(&fourth, made("child-3"), 11), Err(Fault::ChildTaken), "a Thread is one task's");
}

#[test]
fn a_thread_that_another_task_is_handed_out_from_is_not_taken_for_a_new_childs() {
    let rig = Rig::new("circle");
    // The stand-in names the first Thread that it makes `thread-1`. Here that is the name of a conversation of the agent that does the work, which has handed out a task of its own.
    let elsewhere = rig.waiting_as(&Case { caller: conversation("thread-1"), ..case(&rig.world, "press-1") });
    let id = rig.waiting("press-2");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Unproven(_)), "{refused}");
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Uncertain, "nothing is sent again by itself, and a person says what the Thread was");
    assert!(task.child.is_none());
    assert_eq!(rig.op(&elsewhere).phase, Phase::Waiting, "the task of the conversation that was taken for a child is left as it was");
    assert_eq!(rig.agents.sessions(), 1);
}

#[test]
fn twenty_presses_at_one_moment_from_one_thread_make_no_more_than_the_caps_allow() {
    let rig = Rig::with("fan-out", FakeAgents::new().slow(Duration::from_millis(30)));
    let limits = Limits { hourly: 100, ..Limits::default() };
    let written: Vec<Result<OperationId, Refused>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..20)
            .map(|at| {
                let rig = &rig;
                scope.spawn(move || propose_with(&rig.world, &case(&rig.world, &format!("press-{at}")), &limits).map(|one| one.id))
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    let ids: Vec<OperationId> = written.iter().filter_map(|one| one.as_ref().ok().cloned()).collect();
    assert_eq!(ids.len(), limits.proposed, "only as many as may wait for a yes are written down: {written:?}");
    for refused in written.iter().filter_map(|one| one.as_ref().err()) {
        assert_eq!(*refused, Refused::Fault(Fault::Limit(Limit::Proposed { most: limits.proposed })));
    }

    for id in &ids {
        rig.dispatcher("run-setup").approve(id, &rig.here()).unwrap();
    }
    let started: Vec<Result<Dispatched, Refused>> = std::thread::scope(|scope| {
        let runs: Vec<_> = ids
            .iter()
            .map(|id| {
                let rig = &rig;
                scope.spawn(move || rig.dispatcher_with("run-a", limits).dispatch(id, &rig.here()))
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    let went = started.iter().filter(|one| matches!(one, Ok(Dispatched::Started { .. }))).count();
    assert_eq!(went, limits.per_thread, "{started:?}");
    for refused in started.iter().filter_map(|one| one.as_ref().err()) {
        assert_eq!(*refused, Refused::Fault(Fault::Limit(Limit::PerThread { most: limits.per_thread })));
    }
    assert_eq!(rig.agents.sessions(), limits.per_thread, "no Thread was started that the cap did not allow");
    let book = rig.book();
    assert_eq!(book.all().iter().filter(|one| one.phase == Phase::Running).count(), limits.per_thread);
    assert_eq!(book.all().iter().filter(|one| one.phase == Phase::Waiting).count(), limits.proposed - limits.per_thread, "what could not start waits, and is not lost");
}
