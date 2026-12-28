use crate::assistant_tasks::{deliver::Ending, fakes::{Reply, Rig, Standing}, fixtures::{ACCOUNT, case, child},
    id::OperationId, phase::Phase, record::{AskKind, Caller, FollowState}, report::End, steer::{Actor, FollowUp, Followed}};
use crate::assistants::{binding::Identity, handover::sibling_context, opening::{remember, save_session}};

fn conversations(rig: &Rig) -> (OperationId, Caller) {
    let world = &rig.world;
    let cleared = world.people.clear(&world.owner, "", &world.root).unwrap();
    let who = Identity { host: String::new(), agent: "claude".into(), account: ACCOUNT.into() };
    let mut offer = case(world, "bound");
    let source = remember(&world.people, &world.owner, &cleared, &who, &offer.caller.thread).unwrap();
    let destination = save_session(&world.people, &world.owner, &cleared, &who, "other-thread", Some(&source)).unwrap();
    offer.caller.binding = Some(source);
    let id = rig.waiting_as(&offer);
    rig.dispatcher("first").dispatch(&id, &rig.here()).unwrap();
    (id, Caller { thread: "other-thread".into(), binding: Some(destination), ..offer.caller })
}

#[test]
fn only_another_conversation_of_the_same_identity_gets_a_stable_recap() {
    let rig = Rig::new("sibling-context");
    let (id, to) = conversations(&rig);
    let people = rig.world.read_people();
    let packet = |book: &crate::assistant_tasks::book::Book| sibling_context(&people, book, &rig.world.owner, &to, 1000);
    let first = packet(&rig.book()).unwrap();
    let task = rig.op(&id);
    assert!(first.text.contains(&task.title));
    assert!(sibling_context(&people, &rig.book(), &rig.world.owner, &task.caller, 1000).is_none());
    rig.asking(&task.child.unwrap().native, "question", AskKind::Question);
    let changed = packet(&rig.book()).unwrap();
    assert_ne!(changed.receipt, first.receipt);
    assert!(changed.text.contains(&rig.op(&id).asks[0].text));
    let mut book = rig.book();
    book.revision += 1;
    assert_eq!(packet(&book).unwrap().receipt, changed.receipt);
    for field in 0..6 {
        let mut book = rig.book();
        let at = book.slot(&id).unwrap();
        let task = book.op_mut(at);
        match field {
            0 => task.account.push('x'),
            1 => task.owner = crate::assistants::id::AssistantId::fresh(|id| id == &rig.world.owner).unwrap(),
            2 => task.project = crate::assistants::id::ProjectId::of("", &rig.world.root.join("src")),
            3 => task.caller.binding = to.binding.clone(),
            4 => task.host.push('x'),
            _ => task.executor.agent.push('x'),
        }
        task.digest = task.basis().digest();
        assert!(packet(&book).is_none());
    }
}

fn queue(rig: &Rig, id: &OperationId, press: &str) {
    let ask = FollowUp { id, by: Actor::Person, press, text: press };
    assert_eq!(rig.dispatcher("initial").queue_follow_up(&ask, &rig.here()), Ok(Followed::Queued));
}

#[test]
fn only_one_queued_message_leaves_per_delivered_round_even_across_restarts() {
    let rig = Rig::new("carry-round");
    let (id, _) = conversations(&rig);
    let native = rig.op(&id).child.unwrap().native;
    let ask = FollowUp { id: &id, by: Actor::Person, press: "first", text: "first" };
    assert_eq!(rig.dispatcher("initial").follow_up(&ask, &rig.here()), Ok(Followed::Queued));
    let rev = rig.book().revision();
    queue(&rig, &id, "first");
    assert_eq!(rig.book().revision(), rev);
    queue(&rig, &id, "second");
    let next = rig.dispatcher("next").waking(rig.here());
    next.restore().unwrap();
    assert!(rig.agents.messages().is_empty());
    let end = End { how: Ending::Done, words: "finished" };
    rig.dispatcher("initial").finished(&child(&native), &end).unwrap();
    rig.agents.set(&native, Standing::Resting(None));
    next.restore().unwrap();
    next.restore().unwrap();
    assert_eq!(rig.agents.messages().len(), 1);
    assert_eq!(rig.agents.messages()[0].text, "first");
    assert_eq!(rig.op(&id).round, 1);
    rig.agents.set(&native, Standing::Resting(None));
    next.finished(&child(&native), &end).unwrap();
    assert_eq!(rig.agents.messages()[1].text, "second");
    assert!(!rig.op(&id).queued());
    assert_eq!(rig.agents.sessions(), 1);
}

#[test]
fn closing_the_binding_or_changing_accounts_invalidates_only_that_queue() {
    let rig = Rig::new("carry-binding");
    let (id, to) = conversations(&rig);
    let mut offer = case(&rig.world, "peer");
    offer.caller = to;
    let peer = rig.waiting_as(&offer);
    rig.dispatcher("peer").dispatch(&peer, &rig.here()).unwrap();
    queue(&rig, &id, "first");
    queue(&rig, &peer, "second");
    rig.world.people.close_binding(&rig.world.owner, rig.op(&id).caller.binding.as_ref().unwrap()).unwrap();
    rig.dispatcher("after").restore().unwrap();
    assert!(!rig.op(&id).queued());
    assert!(rig.op(&peer).queued());
    let mut here = rig.here();
    here.account = "different";
    rig.dispatcher("changed").waking(here).restore().unwrap();
    assert!(!rig.op(&peer).queued());
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn a_lost_send_receipt_holds_the_next_instruction_and_never_replays_the_first() {
    let rig = Rig::new("carry-loss");
    let (id, native) = rig.running("task");
    queue(&rig, &id, "one");
    queue(&rig, &id, "two");
    rig.agents.set(&native, Standing::Resting(None));
    rig.agents.script_follow([Reply::LostAfter("disconnected")]);
    let run = rig.dispatcher("first").waking(rig.here());
    run.finished(&child(&native), &End { how: Ending::Done, words: "ok" }).unwrap();
    rig.agents.set(&native, Standing::Resting(None));
    rig.dispatcher("later").waking(rig.here()).restore().unwrap();
    let task = rig.op(&id);
    assert!(matches!(task.follows[0].state, FollowState::Unproven { .. }));
    assert_eq!(task.carry().unwrap()[0].press, "two");
    assert_eq!(rig.agents.messages().len(), 1);
}

#[test]
fn a_question_keeps_its_receipt_across_replay_and_never_releases_work() {
    let rig = Rig::new("carry-question");
    let (id, native) = rig.running("task");
    let route = rig.asking(&native, "request", AskKind::Question);
    queue(&rig, &id, "later");
    let rows = || rig.op(&id).pending_questions(1000).collect::<Vec<_>>();
    let first = rows();
    assert_eq!(first.len(), 1);
    for run in ["later", "again"] {
        rig.dispatcher(run).waking(rig.here()).restore().unwrap();
        assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer);
        assert_eq!(rig.book().questions_for(&route.conversation), vec![route.clone()]);
        assert_eq!(rows(), first);
    }
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn a_refused_send_waits_for_confirmation_without_losing_the_first_instruction() {
    let rig = Rig::new("carry-refusal");
    let (id, native) = rig.running("task");
    queue(&rig, &id, "retry-me");
    rig.agents.set(&native, Standing::Resting(None));
    rig.agents.script_follow([Reply::Nothing("offline")]);
    let run = rig.dispatcher("first").waking(rig.here());
    run.finished(&child(&native), &End { how: Ending::Done, words: "ok" }).unwrap();
    let next = rig.dispatcher("restarted").waking(rig.here());
    next.restore().unwrap();
    assert!(rig.agents.messages().is_empty());
    assert_eq!(rig.op(&id).carry().unwrap()[0].text, "retry-me");
    assert!(matches!(next.wake_queued(&id, &rig.here(), true), Ok(Some(Followed::Sent { .. }))));
    assert_eq!(rig.agents.messages().len(), 1);
    assert!(!rig.op(&id).queued());
}

#[test]
fn restart_never_writes_to_an_edit_worker_without_a_person() {
    use crate::assistant_tasks::{fixtures::edits, fakes::commit_repo};
    let rig = Rig::new("carry-edit");
    assert!(commit_repo(&rig.world.root));
    let id = rig.waiting_as(&edits(&rig.world, "work"));
    let run = rig.dispatcher("first");
    run.dispatch(&id, &rig.here()).unwrap();
    let native = rig.op(&id).child.unwrap().native;
    queue(&rig, &id, "edit");
    rig.agents.set(&native, Standing::Resting(None));
    run.finished(&child(&native), &End { how: Ending::Done, words: "finished" }).unwrap();
    let next = rig.dispatcher("after").waking(rig.here());
    next.restore().unwrap();
    assert!(rig.agents.messages().is_empty());
    assert!(rig.op(&id).queued());
    assert!(matches!(next.wake_queued(&id, &rig.here(), true), Ok(Some(Followed::Sent { .. }))));
    assert_eq!(rig.agents.messages().len(), 1);
}
