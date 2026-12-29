//! Stopping the work of one task: the Thread that is addressed stops and no other, what it wrote and the Worktree it worked in stay as they are, a stop that cannot be proven is told so, and
//! nothing that holds back a start (a grant, a budget, an account) holds back a stop.

use super::Fault;
use super::dispatch::Dispatcher;
use super::fakes::{FakeAgents, Reply, Rig, Standing, commit_repo, trees_of};
use super::fixtures::{edits, parent};
use super::phase::{Outcome, Phase, Reason};
use super::recover::Choice;
use super::record::Caller;
use super::refusal::Refused;
use super::steer::{Actor, FollowUp, Followed, Stopped};
use std::path::Path;

#[test]
fn stopping_one_task_stops_that_one_and_no_sibling() {
    let rig = Rig::new("stop-one");
    let (first, first_thread) = rig.running("press-1");
    let (second, second_thread) = rig.running("press-2");
    let (third, third_thread) = rig.running("press-3");

    assert_eq!(rig.dispatcher("run-a").stop(&second, Actor::Person).unwrap(), Stopped::Now);
    assert_eq!(rig.agents.stops(), vec![second_thread.clone()], "the stop named one Thread, and only that one");
    for (id, native) in [(&first, &first_thread), (&third, &third_thread)] {
        assert_eq!(rig.op(id).phase, Phase::Running);
        assert_eq!(rig.agents.standing(native), Some(Standing::Live), "a sibling goes on");
    }
    let task = rig.op(&second);
    assert_eq!((task.phase, task.reason), (Phase::Interrupted, Some(Reason::Stopped)));
    assert!(task.stopping.is_none() && task.outcome.is_none() && task.report.is_none());
    assert_eq!(task.child.as_ref().map(|child| child.native.clone()), Some(second_thread.clone()), "the task still points at its Thread, where its history is");
    assert_eq!(rig.agents.standing(&second_thread), Some(Standing::Resting(Some("stopped part of the way".to_string()))), "what the Thread had done is left with it");
    assert_eq!(rig.agents.sessions(), 3);
}

#[test]
fn a_stop_that_was_made_is_not_made_again() {
    let rig = Rig::new("stop-twice");
    let (id, native) = rig.running("press-1");
    let dispatcher = rig.dispatcher("run-a");
    assert_eq!(dispatcher.stop(&id, Actor::Person).unwrap(), Stopped::Now);
    assert_eq!(dispatcher.stop(&id, Actor::Person).unwrap(), Stopped::Already);
    assert_eq!(rig.dispatcher("run-b").stop(&id, Actor::Person).unwrap(), Stopped::Already);
    assert_eq!(rig.agents.stops(), vec![native]);
}

#[test]
fn nothing_that_holds_back_a_start_holds_back_a_stop() {
    let rig = Rig::new("stop-always");
    let (id, native) = rig.running("press-1");
    rig.authority.refuse("the grant ran out");
    rig.spend.spent("the budget of this folder is spent");
    assert_eq!(rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap(), Stopped::Now);
    assert_eq!(rig.agents.stops(), vec![native]);
}

#[test]
fn only_a_person_or_the_thread_that_handed_the_task_out_may_stop_it() {
    let rig = Rig::new("stop-actors");
    let (id, native) = rig.running("press-1");
    let (other, _) = rig.running("press-2");
    let sibling = parent("parent-2");
    let own = Caller { host: String::new(), agent: "codex".to_string(), thread: native.clone(), binding: None };
    for stranger in [&sibling, &own] {
        assert_eq!(rig.dispatcher("run-a").stop(&id, Actor::Parent(stranger)).unwrap_err(), Refused::ForeignThread);
    }
    assert!(rig.agents.stops().is_empty());
    assert_eq!(rig.op(&id).phase, Phase::Running);
    assert_eq!(rig.dispatcher("run-a").stop(&id, Actor::Parent(&parent("parent-1"))).unwrap(), Stopped::Now);
    assert_eq!(rig.op(&other).phase, Phase::Running);
}

#[test]
fn a_task_that_has_not_started_or_that_is_over_is_not_stopped() {
    let rig = Rig::new("stop-phases");
    let waiting = rig.waiting("press-1");
    let refused = rig.dispatcher("run-a").stop(&waiting, Actor::Person).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::Waiting, .. })), "{refused}");

    let (over, _) = rig.running("press-2");
    rig.ended(&over, Outcome::Done);
    let refused = rig.dispatcher("run-a").stop(&over, Actor::Person).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::Ended, .. })), "{refused}");
    assert!(rig.agents.stops().is_empty());
}

#[test]
fn a_stop_for_a_thread_on_another_computer_is_not_made_from_here() {
    let rig = Rig::new("stop-elsewhere");
    let (id, _) = rig.running("press-1");
    let other = FakeAgents::on("box");
    let asks = Dispatcher { starter: &other, finder: &other, ..rig.dispatcher("run-a") };
    assert_eq!(asks.stop(&id, Actor::Person).unwrap_err(), Refused::Elsewhere { approved: String::new(), here: "box".to_string() });
    assert!(other.stops().is_empty() && rig.agents.stops().is_empty());
}

#[test]
fn a_stop_that_the_door_refused_leaves_the_task_running_with_a_note() {
    let rig = Rig::new("stop-refused");
    let (id, native) = rig.running("press-1");
    rig.agents.script_stop([Reply::Nothing("the Thread would not stop")]);
    let refused = rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap_err();
    assert_eq!(refused, Refused::NotStopped("the Thread would not stop".to_string()));
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert!(task.stopping.is_none() && task.note.as_deref() == Some("the Thread would not stop"));
    assert_eq!(rig.agents.standing(&native), Some(Standing::Live));
    assert_eq!(rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap(), Stopped::Now, "a person asking again is a new try");
    assert_eq!(rig.op(&id).stops, 2);
}

#[test]
fn a_stop_that_cannot_be_proven_is_told_so_and_is_settled_by_a_look_or_by_a_person() {
    let rig = Rig::new("stop-unproven");
    let (id, native) = rig.running("press-1");
    rig.agents.script_stop([Reply::LostBefore("the connection broke")]);
    let refused = rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap_err();
    assert!(matches!(refused, Refused::StopUnproven(_)), "{refused}");
    let task = rig.op(&id);
    assert_eq!((task.phase, task.reason), (Phase::Uncertain, Some(Reason::StopUnproven)));
    assert!(task.stopping.is_some() && task.child.is_some());
    assert!(rig.agents.stops().is_empty());

    // The Thread is working, so a look does not prove the stop.
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.unsure, vec![id.clone()]);
    assert_eq!(rig.op(&id).phase, Phase::Uncertain);

    // A person says it did not work: the task runs again, and nothing was sent by that.
    rig.dispatcher("run-b").reconcile(&id, Choice::StillRunning).unwrap();
    rig.dispatcher("run-b").reconcile(&id, Choice::StillRunning).unwrap();
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert!(task.stopping.is_none() && task.reason.is_none());

    // The stop that arrives but whose answer is lost is proven by a look: the Thread is at rest.
    rig.agents.script_stop([Reply::LostAfter("the connection broke after the stop")]);
    assert!(matches!(rig.dispatcher("run-b").stop(&id, Actor::Person).unwrap_err(), Refused::StopUnproven(_)));
    assert_eq!(rig.agents.standing(&native), Some(Standing::Resting(Some("stopped part of the way".to_string()))));
    let restored = rig.dispatcher("run-c").restore().unwrap();
    assert_eq!(restored.stopped, vec![id.clone()]);
    let task = rig.op(&id);
    assert_eq!((task.phase, task.reason), (Phase::Interrupted, Some(Reason::Stopped)));
    assert!(task.stopping.is_none());
}

#[test]
fn a_person_can_say_that_a_stop_that_could_not_be_proven_worked() {
    let rig = Rig::new("stop-said");
    let (id, _) = rig.running("press-1");
    rig.agents.script_stop([Reply::LostBefore("the connection broke")]);
    rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap_err();
    rig.dispatcher("run-a").reconcile(&id, Choice::Stopped).unwrap();
    rig.dispatcher("run-a").reconcile(&id, Choice::Stopped).unwrap();
    let task = rig.op(&id);
    assert_eq!((task.phase, task.reason), (Phase::Interrupted, Some(Reason::Stopped)));
    let wrong = rig.dispatcher("run-a").reconcile(&id, Choice::StillRunning).unwrap_err();
    assert!(matches!(wrong, Refused::Fault(Fault::Choice(_))), "{wrong}");
}

#[test]
fn asking_to_stop_again_after_a_stop_that_could_not_be_proven_is_a_new_try() {
    let rig = Rig::new("stop-retry");
    let (id, native) = rig.running("press-1");
    rig.agents.script_stop([Reply::LostBefore("the connection broke")]);
    rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap_err();
    assert_eq!(rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap(), Stopped::Now);
    assert_eq!(rig.agents.stops(), vec![native]);
    let task = rig.op(&id);
    assert_eq!((task.phase, task.stops), (Phase::Interrupted, 2));
}

#[test]
fn a_stop_that_a_restart_cut_short_is_settled_by_where_the_thread_stands() {
    let rig = Rig::new("stop-restart");
    let (resting, resting_thread) = rig.running("press-1");
    let (working, _) = rig.running("press-2");
    for id in [&resting, &working] {
        rig.world.tasks.change(|book, now| book.claim_stop(id, "run-crashed", now)).unwrap();
    }
    rig.agents.set(&resting_thread, Standing::Resting(None));
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.stopped, vec![resting.clone()], "at rest: it stopped");
    assert_eq!(restored.unsure, vec![working.clone()], "still working: not proven");
    assert_eq!(rig.op(&resting).phase, Phase::Interrupted);
    assert_eq!(rig.op(&working).phase, Phase::Uncertain);
}

#[test]
fn a_stopped_task_is_gone_on_with_by_a_follow_up_in_the_same_thread() {
    let rig = Rig::new("stop-then-follow");
    let (id, native) = rig.running("press-1");
    rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap();
    let got = rig.dispatcher("run-a").follow_up(&FollowUp { id: &id, by: Actor::Person, press: "f-1", text: "go on from where you stopped" }, &rig.here()).unwrap();
    assert_eq!(got, Followed::Sent { seq: 1 });
    let task = rig.op(&id);
    assert_eq!((task.phase, task.reason, task.round), (Phase::Running, None, 0));
    assert_eq!(rig.agents.messages()[0].native, native);
    assert_eq!(rig.agents.sessions(), 1);
}

#[test]
fn what_a_stopped_task_changed_in_its_worktree_stays_for_review() {
    let rig = Rig::new("stop-worktree");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    let id = rig.waiting_as(&edits(&rig.world, "press-1"));
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap();
    let place = rig.op(&id).place.expect("it works in a Worktree of its own");
    let notes = Path::new(&place.cwd).join("notes.txt");
    std::fs::write(&notes, "half of the change\n").unwrap();

    assert_eq!(rig.dispatcher("run-a").stop(&id, Actor::Person).unwrap(), Stopped::Now);
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "half of the change\n");
    assert_eq!(rig.op(&id).place.as_ref(), Some(&place));
    assert_eq!(trees_of(&rig.world.root), 2);
    assert!(rig.op(&id).packet.text.is_none() && rig.op(&id).report.is_none());
}

#[test]
fn the_same_thread_under_another_binding_cannot_steer_the_task() {
    let rig = Rig::new("other-binding");
    let (id, _) = rig.running("first");
    let mut caller = rig.op(&id).caller;
    caller.binding = Some(crate::assistants::id::BindingId::fresh(|_| false).unwrap());
    let by = Actor::Parent(&caller);
    let next = rig.dispatcher("next");
    assert_eq!(next.stop(&id, by), Err(Refused::ForeignThread));
    let ask = FollowUp { id: &id, by, press: "next", text: "continue" };
    assert_eq!(next.follow_up(&ask, &rig.here()), Err(Refused::ForeignThread));
    assert!(rig.agents.stops().is_empty() && rig.agents.messages().is_empty());
}

#[test]
fn a_delayed_stop_reply_cannot_clear_a_retry_or_stop_a_resumed_thread() {
    let rig = Rig::new("stop-late-reply");
    let (id, _) = rig.running("first");
    let tasks = &rig.world.tasks;
    tasks.change(|book, now| book.claim_stop(&id, "first", now)).unwrap();
    let old = rig.op(&id).stopping.unwrap();
    tasks.change(|book, now| book.claim_stop(&id, "second", now)).unwrap();
    let before = rig.op(&id);
    for reply in [Ok(()), Err(super::ports::Failed::Nothing("closed".into())), Err(super::ports::Failed::Unknown("offline".into()))] {
        assert_eq!(tasks.change(|book, now| book.apply_stop_reply(&id, &old.key, &reply, now)), Err(Fault::StopBusy));
    }
    assert_eq!(rig.op(&id), before);
}

#[test]
fn losing_a_running_executor_before_a_follow_up_never_starts_another() {
    let rig = Rig::new("follow-lost-live");
    let (id, native) = rig.running("first");
    let ask = FollowUp { id: &id, by: Actor::Person, press: "more", text: "continue" };
    rig.agents.set(&native, Standing::Gone);
    let next = rig.dispatcher("second");
    assert_eq!(next.follow_up(&ask, &rig.here()), Err(Refused::NoThread));
    assert_eq!(next.restore().unwrap().gone, vec![id.clone()]);
    assert!(next.restore().unwrap().gone.is_empty());
    assert!(rig.op(&id).report.is_none());
    rig.agents.set(&native, Standing::Live);
    assert!(matches!(next.follow_up(&ask, &rig.here()), Ok(Followed::Sent { .. })));
    assert!(matches!(next.follow_up(&ask, &rig.here()), Ok(Followed::Already { .. })));
    assert_eq!(rig.agents.messages().len(), 1);
    assert_eq!(rig.agents.seen().len(), 1);
    assert_eq!(rig.authority.spent().len(), 1);
}
