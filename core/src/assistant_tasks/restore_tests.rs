//! What is done with a start whose answer was lost, a restart in the middle of a start, a Thread that is gone and a link that was not written. Only what is proven changes a task, and nothing here
//! starts a Thread.

use super::Fault;
use super::dispatch::Dispatched;
use super::fakes::{Reply, Rig, Standing};
use super::id::OperationId;
use super::limits::Limits;
use super::phase::{Outcome, Phase, Reason};
use super::recover::Choice;
use super::record::Child;
use super::refusal::Refused;
use super::restore::Restored;

/// The program stopped right after the try was marked: nothing of what came of it was written.
fn marked_by(rig: &Rig, id: &OperationId, run: &str) {
    rig.world.tasks.change(|book, now| book.claim(id, run, &Limits::default(), now)).unwrap();
}

#[test]
fn a_start_whose_answer_was_lost_is_found_by_its_key_after_a_restart() {
    let rig = Rig::new("lost-after");
    rig.agents.script([Reply::LostAfter("the connection broke after the request")]);
    let id = rig.waiting("press-1");
    let refused = rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Unproven(_)), "{refused}");
    assert_eq!(rig.op(&id).phase, Phase::Uncertain);

    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored, Restored { adopted: vec![id.clone()], ..Restored::default() });
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert_eq!(task.child.as_ref().map(|child| child.native.clone()), rig.agents.native_of(&id.key(1)));
    assert!(task.linked && task.start.is_none() && task.reason.is_none());
    assert_eq!((rig.agents.seen().len(), rig.agents.sessions()), (1, 1), "found, not started again");
}

#[test]
fn a_restart_in_the_middle_of_a_start_finds_the_thread_that_the_start_made() {
    let rig = Rig::new("crash-found");
    let id = rig.waiting("press-1");
    marked_by(&rig, &id, "run-crashed");
    let native = rig.agents.launched(&id.key(1));
    let got = rig.dispatcher("run-b").dispatch(&id, &rig.here()).unwrap();
    assert_eq!(got, Dispatched::Already { native });
    assert!(rig.agents.seen().is_empty(), "nothing was sent: the Thread was found");
    assert_eq!(rig.op(&id).phase, Phase::Running);
}

#[test]
fn the_restore_pass_finds_the_thread_of_a_try_that_a_restart_cut_short() {
    let rig = Rig::new("restore-found");
    let id = rig.waiting("press-1");
    marked_by(&rig, &id, "run-crashed");
    rig.agents.launched(&id.key(1));
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.adopted, vec![id.clone()]);
    assert_eq!(rig.op(&id).phase, Phase::Running);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn a_try_of_this_very_run_is_not_a_try_that_a_restart_cut_short() {
    let rig = Rig::new("same-run");
    let id = rig.waiting("press-1");
    marked_by(&rig, &id, "run-a");
    assert_eq!(rig.dispatcher("run-a").restore().unwrap(), Restored::default());
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Waiting);
    assert!(task.start.is_some(), "it is being made, and the run that makes it is this one");
}

#[test]
fn a_restart_in_the_middle_of_a_start_that_cannot_be_proven_is_left_for_a_person() {
    let rig = Rig::new("crash-unproven");
    let id = rig.waiting("press-1");
    marked_by(&rig, &id, "run-crashed");
    let refused = rig.dispatcher("run-b").dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::Uncertain, .. })), "{refused}");
    assert!(rig.agents.seen().is_empty(), "a start that cannot be proven is not made again by itself");
    let task = rig.op(&id);
    assert_eq!((task.phase, task.reason), (Phase::Uncertain, Some(Reason::StartUnproven)));

    // A person says it did not happen: the task waits again, the same word twice changes nothing, and the next try has a key of its own.
    let people = rig.dispatcher("run-b");
    people.reconcile(&id, Choice::NotStarted).unwrap();
    people.reconcile(&id, Choice::NotStarted).unwrap();
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Waiting);
    assert!(task.start.is_none() && task.reason.is_none());
    assert!(matches!(people.dispatch(&id, &rig.here()).unwrap(), Dispatched::Started { .. }));
    assert_eq!(rig.agents.seen().iter().map(|ask| ask.key.clone()).collect::<Vec<_>>(), vec![id.key(2)]);
}

#[test]
fn a_person_can_say_which_thread_a_start_made() {
    let rig = Rig::new("adopt");
    rig.agents.script([Reply::LostBefore("the connection broke")]);
    let id = rig.waiting("press-1");
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    let people = rig.dispatcher("run-a");
    people.reconcile(&id, Choice::Adopt { native: "thread-77".to_string() }).unwrap();
    people.reconcile(&id, Choice::Adopt { native: "thread-77".to_string() }).unwrap();
    let task = rig.op(&id);
    assert_eq!(task.phase, Phase::Running);
    assert_eq!(task.child.as_ref().map(|child| child.native.as_str()), Some("thread-77"));
    assert!(task.linked, "a Thread that a person names is linked like any other");
    let other = people.reconcile(&id, Choice::Adopt { native: "thread-78".to_string() }).unwrap_err();
    assert!(matches!(other, Refused::Fault(Fault::Choice(_))), "{other}");
    assert_eq!(rig.op(&id).child.as_ref().map(|child| child.native.as_str()), Some("thread-77"));
}

#[test]
fn a_person_can_stop_following_a_start_that_cannot_be_proven() {
    let rig = Rig::new("drop");
    rig.agents.script([Reply::LostBefore("the connection broke")]);
    let id = rig.waiting("press-1");
    rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap_err();
    let people = rig.dispatcher("run-a");
    people.reconcile(&id, Choice::Drop).unwrap();
    people.reconcile(&id, Choice::Drop).unwrap();
    let task = rig.op(&id);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Dropped)));
    assert!(task.start.is_none() && task.packet.text.is_none());
    let refused = people.dispatch(&id, &rig.here()).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Phase { phase: Phase::Ended, .. })), "{refused}");
    assert_eq!(rig.agents.seen().len(), 1);
}

#[test]
fn only_a_start_that_could_not_be_proven_is_settled_by_a_person() {
    let rig = Rig::new("wrong-choice");
    let id = rig.waiting("press-1");
    let refused = rig.dispatcher("run-a").reconcile(&id, Choice::Drop).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Choice(_))), "{refused}");
    assert_eq!(rig.op(&id).phase, Phase::Waiting);
}

#[test]
fn a_computer_that_cannot_be_asked_proves_nothing_either_way() {
    let rig = Rig::new("blind");
    let id = rig.waiting("press-1");
    marked_by(&rig, &id, "run-crashed");
    rig.agents.launched(&id.key(1));
    rig.agents.blind(true);
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored, Restored { unsure: vec![id.clone()], ..Restored::default() });
    assert_eq!(rig.op(&id).phase, Phase::Uncertain);

    // A look that can ask finds the Thread, and the task is the Thread's.
    rig.agents.blind(false);
    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.adopted, vec![id.clone()]);
    assert_eq!(rig.op(&id).phase, Phase::Running);
}

#[test]
fn a_task_whose_thread_is_gone_is_interrupted_and_a_session_that_is_held_stays_as_it_is() {
    let rig = Rig::new("gone-and-held");
    let (first, second) = (rig.waiting("press-1"), rig.waiting("press-2"));
    let dispatcher = rig.dispatcher("run-a");
    let native_of = |id: &OperationId| match dispatcher.dispatch(id, &rig.here()).unwrap() {
        Dispatched::Started { native, .. } => native,
        other => panic!("started now: {other:?}"),
    };
    let (gone, held) = (native_of(&first), native_of(&second));
    rig.agents.set(&gone, Standing::Gone);
    rig.agents.set(&held, Standing::Resting(Some("all of it is checked".to_string())));

    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored, Restored { gone: vec![first.clone()], ..Restored::default() });
    let task = rig.op(&first);
    assert_eq!((task.phase, task.reason), (Phase::Interrupted, Some(Reason::Gone)));
    assert_eq!(task.child.as_ref().map(|child| child.native.clone()), Some(gone), "what it did stays where it is: the task still points at its Thread");
    assert_eq!(rig.op(&second).phase, Phase::Running, "a session that the provider holds is not the program's to end");

    let before = rig.book().revision();
    assert_eq!(rig.dispatcher("run-b").restore().unwrap(), Restored::default());
    assert_eq!(rig.book().revision(), before, "a pass that finds everything in order writes nothing");
}

#[test]
fn a_link_that_was_not_written_is_written_at_the_next_restore() {
    let rig = Rig::new("link-later");
    let id = rig.waiting("press-1");
    marked_by(&rig, &id, "run-a");
    let native = rig.agents.launched(&id.key(1));
    // The program stopped after the Thread was written in the task and before it was written in the assistant's own record.
    rig.world.tasks.change(|book, now| book.started(&id, Child { native: native.clone(), started: now }, now)).unwrap();
    assert!(!rig.op(&id).linked);
    assert!(rig.world.read_people().owner_of_task(id.as_str()).is_none());

    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored, Restored { linked: vec![id.clone()], ..Restored::default() });
    assert!(rig.op(&id).linked);
    assert!(rig.world.read_people().owner_of_task(id.as_str()).is_some());
    assert_eq!(rig.dispatcher("run-b").restore().unwrap(), Restored::default());
}

#[test]
fn link_repair_leaves_a_reassigned_conversation_alone_and_repairs_its_peer() {
    use crate::assistants::{agent::Part, binding::Identity};
    use super::fixtures::case;

    let rig = Rig::new("repair-owner");
    let people = &rig.world.people;
    let project = crate::assistants::id::ProjectId::of("", &rig.world.root);
    let mut offer = case(&rig.world, "bound");
    let who = Identity { host: offer.caller.host.clone(), agent: offer.caller.agent.clone(), account: super::fixtures::ACCOUNT.into() };
    let original = people.bind(&rig.world.owner, Part::Talks, &project, &who).unwrap();
    people.attach_conversation(&rig.world.owner, &original, &offer.caller.thread).unwrap();
    offer.caller.binding = Some(original.clone());
    let old = rig.waiting_as(&offer);
    people.close_binding(&rig.world.owner, &original).unwrap();
    let replacement = people.bind(&rig.world.owner, Part::Talks, &project, &who).unwrap();
    assert!(people.attach_conversation(&rig.world.owner, &replacement, &offer.caller.thread).is_err());
    // Retired local sessions stay reserved. Open the sibling under a
    // different provider session, as the real binding store requires.
    offer.caller.thread = "reopened-review".into();
    people.attach_conversation(&rig.world.owner, &replacement, &offer.caller.thread).unwrap();
    assert_ne!(original, replacement);
    offer.caller.binding = Some(replacement);
    offer.press = "current".into();
    let current = rig.waiting_as(&offer);
    for id in [&old, &current] {
        marked_by(&rig, id, "prior");
        let native = rig.agents.launched(&id.key(1));
        rig.world.tasks.change(|book, now| book.started(id, Child { native: native.clone(), started: now }, now)).unwrap();
    }
    let starts = rig.agents.seen().len();
    let pass = rig.dispatcher("next").restore_window().unwrap();
    assert_eq!(pass.linked, vec![current.clone()]);
    assert!(!rig.op(&old).linked && rig.op(&current).linked);
    assert!(rig.world.read_people().owner_of_task(old.as_str()).is_none());
    assert!(rig.dispatcher("again").restore_window().unwrap().linked.is_empty());
    assert_eq!(rig.agents.seen().len(), starts);

    // The closed caller cannot pass its private result to the sibling.
    rig.world.tasks.change(|book, now| {
        for id in [&old, &current] {
            book.finish(id, super::deliver::Ending::Done, id.as_str(), now, None)?;
        }
        Ok(())
    }).unwrap();
    let sweep = rig.dispatcher("delivery").deliver_owed().unwrap();
    assert_eq!(sweep.waiting, vec![old.clone()]);
    assert_eq!(sweep.delivered, vec![current.clone()]);
    assert_eq!(rig.op(&old).delivery, super::record::Delivery::Owed);
    assert!(rig.dispatcher("retry").deliver_owed().unwrap().delivered.is_empty());
    let heard = rig.parent.heard();
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].task, current);
    assert_eq!(heard[0].to, offer.caller.thread);
}

#[test]
fn the_loss_of_one_worker_with_an_open_request_survives_multiple_reopens() {
    use super::record::AskKind;
    use super::recover::missing_row;

    let rig = Rig::new("gone-open-request");
    let (id, native) = rig.running("first");
    let (other, second) = rig.running("sibling");
    rig.asking(&native, "reuse", AskKind::Question);
    rig.asking(&second, "reuse", AskKind::Access);
    let sibling = rig.op(&other);
    rig.agents.set(&native, Standing::Gone);
    assert_eq!(rig.dispatcher("next").restore().unwrap().gone, vec![id.clone()]);
    let saved = rig.op(&id);
    let row = missing_row(&saved).unwrap();
    assert_eq!(row.1.thread, native);
    assert_ne!(row.0, id.report_key(saved.round));
    assert_ne!(row.0, id.stop_key(saved.stops));
    assert!(!saved.asks.iter().any(|ask| ask.is_live()));
    assert!(missing_row(&sibling).is_none());
    rig.dispatcher("reopen").restore_window().unwrap();
    assert_eq!(missing_row(&rig.op(&id)), Some(row));
    assert_eq!(rig.op(&other), sibling);
    assert!(rig.agents.answers().is_empty() && rig.agents.messages().is_empty());
}

#[test]
fn an_unbound_result_cannot_enter_a_newly_registered_conversation() {
    use crate::assistants::{agent::Part, binding::Identity};

    let rig = Rig::new("claimed-address");
    let people = &rig.world.people;
    let project = crate::assistants::id::ProjectId::of("", &rig.world.root);
    let (id, _) = rig.running("prior");
    let caller = rig.op(&id).caller;
    assert!(caller.binding.is_none());
    let who = Identity { host: caller.host.clone(), agent: caller.agent.clone(), account: super::fixtures::ACCOUNT.into() };
    let original = people.bind(&rig.world.owner, Part::Talks, &project, &who).unwrap();
    people.attach_conversation(&rig.world.owner, &original, &caller.thread).unwrap();
    rig.world.tasks.change(|book, now| book.finish(&id, super::deliver::Ending::Done, "saved", now, None)).unwrap();
    let check = |run: &str| {
        assert_eq!(rig.dispatcher(run).deliver_owed().unwrap().waiting, vec![id.clone()]);
        assert!(rig.parent.heard().is_empty());
    };
    check("open");
    people.close_binding(&rig.world.owner, &original).unwrap();
    check("closed");
}

#[test]
fn revoked_read_access_blocks_a_saved_result_before_the_parent_is_contacted() {
    let rig = Rig::new("owed-read");
    let (id, _) = rig.running("compare");
    rig.world.tasks.change(|book, now| {
        book.finish(&id, super::deliver::Ending::Done, "private findings", now, None)?;
        Ok(())
    }).unwrap();
    let before = rig.op(&id);
    let seen = rig.world.read_people().get(&before.owner).unwrap().revision;
    rig.world.people.revoke_project(&before.owner, seen, &before.project).unwrap();
    for run in ["restart", "reopen"] {
        let next = rig.dispatcher(run);
        next.restore_window().unwrap();
        assert_eq!(next.deliver_owed().unwrap().waiting, vec![id.clone()]);
        assert!(rig.parent.heard().is_empty());
        assert_eq!(rig.op(&id), before);
    }
}
