//! More for the Thread that a task already has: the message goes to that Thread and to no new one, a press is one message, a message whose fate cannot be proven is not sent again by
//! itself, and a task that had ended is taken up again where it was.

use super::Fault;
use super::evidence::WorktreeId;
use super::fakes::{Reply, Rig, Standing};
use super::fixtures::parent;
use super::id::OperationId;
use super::phase::{Outcome, Phase};
use super::record::{Caller, Delivery, FollowState, Kind, Link, Report};
use super::refusal::Refused;
use super::steer::{Actor, FollowUp, Followed};

fn say<'a>(id: &'a OperationId, press: &'a str, text: &'a str) -> FollowUp<'a> {
    FollowUp { id, by: Actor::Person, press, text }
}

/// What the Thread `native` said when it was done: a result that is owed or has been delivered, and the folder that its Worktree was then.
fn with_result(rig: &Rig, id: &OperationId, native: &str, delivery: Delivery) {
    let report = Report { kind: Kind::Result, text: "all of it is checked".to_string(), at: 5, link: Link { host: String::new(), agent: "codex".to_string(), thread: native.to_string() }, cut: false };
    rig.world
        .tasks
        .change(|book, now| {
            let at = book.slot(id)?;
            let one = book.op_mut(at);
            one.report = Some(report);
            one.tree = Some(WorktreeId { device: 1, number: 2, born: 3 });
            one.delivery = delivery;
            one.changed = now;
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_follow_up_goes_to_the_thread_the_task_already_has_and_starts_nothing_new() {
    let rig = Rig::new("follow");
    let (id, native) = rig.running("press-1");
    let got = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap();
    assert_eq!(got, Followed::Sent { seq: 1 });
    let messages = rig.agents.messages();
    assert_eq!(messages.len(), 1);
    assert_eq!((messages[0].native.as_str(), messages[0].text.as_str(), messages[0].key.as_str()), (native.as_str(), "also check the lexer", id.follow_key(1).as_str()));
    assert_eq!((rig.agents.seen().len(), rig.agents.sessions()), (1, 1), "no second Thread");
    let task = rig.op(&id);
    assert_eq!((task.phase, task.attempt, task.round), (Phase::Running, 1, 0));
    assert!(matches!(task.follows[0].state, FollowState::Sent { .. }) && task.follows[0].text.is_none());
    assert_eq!(task.child.as_ref().map(|child| child.native.clone()), Some(native));
}

#[test]
fn the_same_press_twice_is_one_message_and_the_same_press_with_other_words_is_refused() {
    let rig = Rig::new("follow-press");
    let (id, _) = rig.running("press-1");
    let first = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap();
    assert_eq!(first, Followed::Sent { seq: 1 });
    for run in ["run-a", "run-b"] {
        let again = rig.dispatcher(run).follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap();
        assert_eq!(again, Followed::Already { seq: 1 });
    }
    let other = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "check the parser again"), &rig.here()).unwrap_err();
    assert!(matches!(other, Refused::Fault(Fault::PressReused(_))), "{other}");
    assert_eq!(rig.agents.messages().len(), 1);

    let second = rig.dispatcher("run-a").follow_up(&say(&id, "f-2", "and the printer"), &rig.here()).unwrap();
    assert_eq!(second, Followed::Sent { seq: 2 });
    assert_eq!(rig.agents.messages().len(), 2);
}

#[test]
fn two_presses_of_one_message_at_one_moment_send_it_once() {
    let rig = Rig::new("follow-race");
    let (id, _) = rig.running("press-1");
    let answers: Vec<Result<Followed, Refused>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..6).map(|_| scope.spawn(|| rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()))).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(answers.iter().filter(|answer| matches!(answer, Ok(Followed::Sent { .. }))).count(), 1, "{answers:?}");
    for answer in &answers {
        assert!(matches!(answer, Ok(_) | Err(Refused::Fault(Fault::Following { here: true }))), "{answer:?}");
    }
    assert_eq!(rig.agents.messages().len(), 1);
}

#[test]
fn a_follow_up_takes_up_a_task_that_had_ended_in_the_thread_it_had() {
    let rig = Rig::new("follow-ended");
    let (id, native) = rig.running("press-1");
    rig.ended(&id, Outcome::Done);
    with_result(&rig, &id, &native, Delivery::Delivered { at: 6, receipt: "seen".to_string() });
    rig.agents.set(&native, Standing::Resting(Some("all of it is checked".to_string())));

    let got = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "now the printer"), &rig.here()).unwrap();
    assert_eq!(got, Followed::Sent { seq: 1 });
    let task = rig.op(&id);
    assert_eq!((task.phase, task.round, task.outcome), (Phase::Running, 1, None));
    assert!(task.report.is_none() && task.tree.is_none() && task.delivery == Delivery::Owed, "the next result is the next round's: no result and no folder of the round before it stand, and it is owed once more");
    assert_eq!(rig.agents.standing(&native), Some(Standing::Live));
    assert_eq!((rig.agents.sessions(), rig.agents.messages().len()), (1, 1));
}

#[test]
fn a_task_whose_last_result_was_not_delivered_is_not_taken_up_again() {
    let rig = Rig::new("follow-owed");
    let (id, native) = rig.running("press-1");
    rig.ended(&id, Outcome::Done);
    with_result(&rig, &id, &native, Delivery::Owed);
    let refused = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "now the printer"), &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Owed(_))), "{refused}");
    assert!(rig.agents.messages().is_empty());
    assert_eq!(rig.op(&id).phase, Phase::Ended);
}

#[test]
fn a_task_that_waits_for_an_answer_is_not_followed_up_over_its_question() {
    let rig = Rig::new("follow-asks");
    let (id, _) = rig.running("press-1");
    rig.world
        .tasks
        .change(|book, now| {
            let at = book.slot(&id)?;
            book.go(at, Phase::NeedsAnswer, "asked", now)?;
            Ok(())
        })
        .unwrap();
    let refused = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "now the printer"), &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::NeedsAnswer, .. })), "{refused}");
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn only_a_person_or_the_thread_that_handed_the_task_out_may_follow_it_up() {
    let rig = Rig::new("follow-actors");
    let (id, native) = rig.running("press-1");
    let dispatcher = rig.dispatcher("run-a");
    let ask = |by: Actor<'_>, press: &'static str| dispatcher.follow_up(&FollowUp { id: &id, by, press, text: "also check the lexer" }, &rig.here());

    let sibling = parent("parent-2");
    let own = Caller { host: String::new(), agent: "codex".to_string(), thread: native, binding: None };
    for stranger in [&sibling, &own] {
        assert_eq!(ask(Actor::Parent(stranger), "f-1").unwrap_err(), Refused::ForeignThread);
    }
    assert!(rig.agents.messages().is_empty());
    assert!(ask(Actor::Parent(&parent("parent-1")), "f-2").is_ok(), "the Thread that handed it out may");
    assert!(ask(Actor::Person, "f-3").is_ok(), "a person may");
}

#[test]
fn a_message_whose_fate_cannot_be_proven_is_not_sent_again_for_the_same_press() {
    let rig = Rig::new("follow-unproven");
    let (id, _) = rig.running("press-1");
    rig.agents.script_follow([Reply::LostBefore("the connection broke")]);
    let refused = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::SendUnproven(_)), "{refused}");
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running, "the task goes on where it was");
    assert!(matches!(task.follows[0].state, FollowState::Unproven { .. }) && task.follows[0].text.is_none());

    let again = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    assert!(matches!(again, Refused::Fault(Fault::FollowUnproven)), "{again}");
    assert!(rig.agents.messages().is_empty(), "no automatic second send");

    // Another press is another message, asked for on purpose; and a person says what became of the first.
    assert_eq!(rig.dispatcher("run-a").follow_up(&say(&id, "f-2", "also check the lexer"), &rig.here()).unwrap(), Followed::Sent { seq: 2 });
    rig.dispatcher("run-a").settle_follow(&id, "f-1", true).unwrap();
    rig.dispatcher("run-a").settle_follow(&id, "f-1", true).unwrap();
    assert!(matches!(rig.op(&id).follows[0].state, FollowState::Sent { .. }));
    assert_eq!(rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap(), Followed::Already { seq: 1 });
    assert_eq!(rig.agents.messages().len(), 1);
}

#[test]
fn a_person_can_say_that_a_message_did_not_arrive_and_the_press_may_try_again() {
    let rig = Rig::new("follow-not-arrived");
    let (id, _) = rig.running("press-1");
    rig.agents.script_follow([Reply::LostBefore("the connection broke")]);
    rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    rig.dispatcher("run-a").settle_follow(&id, "f-1", false).unwrap();
    let got = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap();
    assert_eq!(got, Followed::Sent { seq: 2 });
    assert_eq!(rig.agents.messages()[0].key, id.follow_key(2));
}

#[test]
fn a_message_that_the_door_refused_is_tried_again_by_the_same_press_with_a_key_of_its_own() {
    let rig = Rig::new("follow-refused");
    let (id, _) = rig.running("press-1");
    rig.agents.script_follow([Reply::Nothing("the Thread is busy")]);
    let refused = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::NotSent("the Thread is busy".to_string()));
    assert!(matches!(rig.op(&id).follows[0].state, FollowState::Refused { .. }));
    assert!(rig.agents.messages().is_empty());
    let got = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap();
    assert_eq!(got, Followed::Sent { seq: 2 });
    assert_eq!(rig.agents.messages()[0].key, id.follow_key(2));
    assert_eq!(rig.op(&id).follows.len(), 1, "one press is one entry");
}

#[test]
fn a_grant_that_was_taken_back_stops_a_follow_up_before_it_is_marked() {
    let rig = Rig::new("follow-grant");
    let (id, _) = rig.running("press-1");
    rig.authority.refuse("the grant ran out");
    let refused = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Grant("the grant ran out".to_string()));
    assert!(rig.op(&id).follows.is_empty());
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn nothing_is_sent_to_a_thread_that_is_gone() {
    let rig = Rig::new("follow-gone");
    let (id, native) = rig.running("press-1");
    rig.agents.set(&native, Standing::Gone);
    rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(rig.op(&id).phase, Phase::Interrupted);
    let refused = rig.dispatcher("run-b").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::NoThread);
    rig.agents.blind(true);
    let refused = rig.dispatcher("run-b").follow_up(&say(&id, "f-2", "also check the lexer"), &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Unasked);
    assert!(rig.agents.messages().is_empty() && rig.op(&id).follows.is_empty());
}

#[test]
fn a_message_that_a_restart_cut_short_cannot_be_told_and_is_left_for_a_person() {
    let rig = Rig::new("follow-restart");
    let (id, _) = rig.running("press-1");
    rig.world.tasks.change(|book, now| book.claim_follow(&id, "run-crashed", "f-1", "also check the lexer", now)).unwrap();
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.unsent, vec![id.clone()]);
    assert!(matches!(rig.op(&id).follows[0].state, FollowState::Unproven { .. }));
    assert_eq!(rig.dispatcher("run-b").restore().unwrap().unsent, Vec::<OperationId>::new(), "said once");
    let refused = rig.dispatcher("run-b").follow_up(&say(&id, "f-1", "also check the lexer"), &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::FollowUnproven)), "{refused}");
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn a_late_follow_acknowledgement_preserves_the_result_after_restart() {
    let rig = Rig::new("follow-after-result");
    let (id, native) = rig.running("press-1");
    rig.world.tasks.change(|book, now| book.claim_follow(&id, "run-a", "f-1", "check again", now)).unwrap();
    rig.ended(&id, Outcome::Done);
    with_result(&rig, &id, &native, Delivery::Owed);
    let next = rig.dispatcher("run-b");
    next.restore().unwrap();
    next.settle_follow(&id, "f-1", true).unwrap();
    let task = rig.op(&id);
    assert_eq!((task.phase, task.round, task.delivery), (Phase::Ended, 0, Delivery::Owed));
    assert_eq!(task.report.unwrap().link.thread, native);
    assert!(matches!(task.follows[0].state, FollowState::Sent { .. }));
}

#[test]
fn a_follow_cannot_start_while_the_child_is_being_stopped() {
    let rig = Rig::new("follow-during-stop");
    let (id, _) = rig.running("press-1");
    rig.world.tasks.change(|book, now| book.claim_stop(&id, "run-a", now)).unwrap();
    let result = rig.dispatcher("run-a").follow_up(&say(&id, "f-1", "check again"), &rig.here());
    assert!(matches!(result, Err(Refused::Fault(Fault::StopBusy))));
    assert!(rig.op(&id).follows.is_empty());
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn a_menu_press_is_bound_to_the_source_even_when_two_conversations_show_identical_words() {
    use super::follow::FollowSource;
    let original = FollowSource {
        owner: "assistant".into(), scope: "project".into(), profile: 77, thread: "east".into(),
        binding: "conversation".into(), project: "local".into(), item: 12, revision: "initial".into(), report: None,
    };
    assert!(original.accepts(&original.clone()));
    for other in [
        FollowSource { owner: "other".into(), ..original.clone() },
        FollowSource { scope: "different".into(), ..original.clone() },
        FollowSource { thread: "west".into(), ..original.clone() },
        FollowSource { profile: 51, ..original.clone() },
        FollowSource { binding: "rebound".into(), ..original.clone() },
        FollowSource { project: "outside".into(), ..original.clone() },
        FollowSource { item: 6, ..original.clone() },
        FollowSource { revision: "replaced".into(), ..original.clone() },
        FollowSource { report: Some("changed".into()), ..original.clone() },
    ] {
        assert!(!original.accepts(&other));
    }
}

#[test]
fn closing_the_caller_prevents_a_saved_follow_up_from_reaching_the_worker() {
    use crate::assistants::{agent::Part, binding::Identity};
    use super::fixtures::case;

    let rig = Rig::new("closed-follow");
    let people = &rig.world.people;
    let project = crate::assistants::id::ProjectId::of("", &rig.world.root);
    let mut offer = case(&rig.world, "bound");
    let who = Identity { host: offer.caller.host.clone(), agent: offer.caller.agent.clone(), account: super::fixtures::ACCOUNT.into() };
    let original = people.bind(&rig.world.owner, Part::Talks, &project, &who).unwrap();
    people.attach_conversation(&rig.world.owner, &original, &offer.caller.thread).unwrap();
    offer.caller.binding = Some(original.clone());
    let old = rig.waiting_as(&offer);
    let next = rig.dispatcher("next");
    next.dispatch(&old, &rig.here()).unwrap();
    let caller = rig.op(&old).caller;
    people.close_binding(&rig.world.owner, &original).unwrap();
    let request = FollowUp { by: Actor::Parent(&caller), ..say(&old, "again", "Check the remaining warnings") };
    assert!(matches!(next.follow_up(&request, &rig.here()), Err(Refused::ForeignThread)));
    assert!(rig.agents.messages().is_empty() && rig.op(&old).follows.is_empty());
}

#[test]
fn a_replayed_result_cannot_resume_a_different_worker() {
    let rig = Rig::new("follow-moved");
    let (id, native) = rig.running("review");
    rig.ended(&id, Outcome::Done);
    with_result(&rig, &id, &native, Delivery::Delivered { at: 12, receipt: "received".into() });
    let mut book = rig.book();
    let at = book.slot(&id).unwrap();
    book.op_mut(at).report.as_mut().unwrap().link.thread.push_str("-reused");
    let saved = book.get(&id).unwrap().clone();
    assert!(matches!(book.claim_follow(&id, "retry", "more", "Inspect the call sites", 20), Err(Fault::Choice(_))));
    assert_eq!(book.get(&id), Some(&saved));
}

#[test]
fn only_the_delivered_result_in_its_bound_conversation_can_seed_a_reply() {
    let rig = Rig::new("follow-source");
    let (id, native) = rig.running("map");
    rig.ended(&id, Outcome::Done);
    with_result(&rig, &id, &native, Delivery::Delivered { at: 9, receipt: "received".into() });
    let mut op = rig.op(&id);
    let key = id.report_key(op.round);
    let thread = op.caller.thread.clone();
    assert!(op.follow_result(&thread, &key).is_none());
    op.caller.binding = Some(crate::assistants::id::BindingId::fresh(|_| false).unwrap());
    assert_eq!(op.follow_result(&thread, &key).unwrap(), op.report.as_ref().unwrap());
    assert!(op.follow_result(&format!("{thread}-other"), &key).is_none());
    assert!(op.follow_result(&thread, &id.report_key(op.round + 1)).is_none());
    op.delivery = Delivery::Owed;
    assert!(op.follow_result(&thread, &key).is_none());
    op.delivery = Delivery::Delivered { at: 11, receipt: "restored".into() };
    op.report.as_mut().unwrap().kind = Kind::Blocker;
    assert!(op.follow_result(&thread, &key).is_none());
}

#[test]
fn a_refused_retry_survives_receipt_rotation_and_a_late_double_click() {
    let rig = Rig::new("follow-rotate");
    let (id, _) = rig.running("start");
    let door = rig.dispatcher("first");
    let again = say(&id, "retry", "Inspect the boundary");
    rig.agents.script_follow([Reply::Nothing("busy")]);
    assert!(matches!(door.follow_up(&again, &rig.here()), Err(Refused::NotSent(_))));
    for n in 1..super::follow::MOST_FOLLOWS {
        door.follow_up(&say(&id, &format!("other-{n}"), "Inspect a dependency"), &rig.here()).unwrap();
    }
    let Followed::Sent { seq } = door.follow_up(&again, &rig.here()).unwrap() else { panic!("retry was refused") };
    let next = rig.dispatcher("next");
    next.follow_up(&say(&id, "another", "Inspect the output"), &rig.here()).unwrap();
    let before = rig.agents.messages().len();
    assert_eq!(next.follow_up(&again, &rig.here()).unwrap(), Followed::Already { seq });
    assert_eq!(rig.agents.messages().len(), before);
}

#[test]
fn a_noncanonical_press_never_reaches_the_thread() {
    let rig = Rig::new("follow-press");
    let (id, _) = rig.running("start");
    let ask = say(&id, "  duplicate  ", "Inspect the other folder");
    assert!(rig.dispatcher("first").follow_up(&ask, &rig.here()).is_err());
    assert!(rig.agents.messages().is_empty() && rig.op(&id).follows.is_empty());
}

#[test]
fn a_retry_offered_while_running_cannot_resume_a_later_result() {
    let rig = Rig::new("follow-earlier-turn");
    let (id, native) = rig.running("handover");
    let follow = say(&id, "inspect", "Review the boundary conditions");
    rig.agents.script_follow([Reply::Nothing("busy")]);
    assert!(matches!(rig.dispatcher("first").follow_up(&follow, &rig.here()), Err(Refused::NotSent(_))));
    rig.ended(&id, Outcome::Done);
    with_result(&rig, &id, &native, Delivery::Delivered { at: 6, receipt: "received".into() });
    rig.agents.set(&native, Standing::Resting(None));
    let next = rig.dispatcher("restart");
    assert!(matches!(next.follow_up(&follow, &rig.here()), Err(Refused::Fault(Fault::Choice(_)))));
    assert!(rig.agents.messages().is_empty());
    assert!(rig.op(&id).report.is_some());
    let fresh = say(&id, "inspect-again", follow.text);
    assert!(matches!(next.follow_up(&fresh, &rig.here()), Ok(Followed::Sent { .. })));
}

#[test]
fn an_interrupted_worker_with_an_open_access_card_cannot_take_a_reply() {
    let rig = Rig::new("follow-card");
    let (id, native) = rig.running("handover");
    rig.asking(&native, "workspace-access", super::record::AskKind::Access);
    let mut restored = rig.book();
    let at = restored.slot(&id).unwrap();
    restored.op_mut(at).phase = Phase::Interrupted;
    let before = restored.get(&id).unwrap().clone();
    assert!(matches!(restored.claim_follow(&id, "after", "next", "Continue the review", 22), Err(Fault::Phase { .. })));
    assert_eq!(restored.get(&id), Some(&before));
}
