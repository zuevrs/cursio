//! Whole paths through the doors with stand-in agents and nothing else: tasks that run side by side and end in another order, work that is stopped and gone on with, starts and Threads that fail,
//! and a restart that finds Threads that are gone, at rest, or holding a session of the provider. Each step goes through the same calls a window or an Automation would make.

use super::Fault;
use super::answer::{Answered, Reply as Say};
use super::deliver::Ending;
use super::fakes::{Reply, Rig, Standing, commit_repo};
use super::fixtures::{Case, case, child, parent};
use super::hand::Go;
use super::id::OperationId;
use super::phase::{Outcome, Phase, Reason};
use super::record::{Access, AskKind, Delivery};
use super::refusal::Refused;
use super::report::{End, Sweep, Told};
use super::steer::{Actor, FollowUp, Followed, Stopped};
use super::store::Tasks;

/// A task for the conversation `parent-1`, handed out through the one door and started: its id and the Thread that does it.
fn hand(rig: &Rig, run: &str, name: &str, access: Access) -> (OperationId, String) {
    let ask = Case { access, ..case(&rig.world, name) };
    let handed = rig.dispatcher(run).hand_out(&ask.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert!(handed.fresh && handed.phase == Phase::Running && handed.held.is_none(), "{handed:?}");
    (handed.id, handed.native.expect("a Thread was started"))
}

/// The Thread `native` ends as `how` says, and the conversation is told.
fn end(rig: &Rig, run: &str, native: &str, how: Ending, words: &str) -> Told {
    rig.dispatcher(run).finished(&child(native), &End { how, words }).unwrap().told
}

#[test]
fn three_tasks_of_one_conversation_run_side_by_side_and_end_in_another_order_each_told_once() {
    let rig = Rig::new("scene-parallel");
    let edits = commit_repo(&rig.world.root);
    let (a, a_native) = hand(&rig, "run-a", "press-a", Access::Read);
    let (b, b_native) = hand(&rig, "run-a", "press-b", Access::Read);
    let (c, c_native) = hand(&rig, "run-a", "press-c", if edits { Access::Edit } else { Access::Read });
    assert_eq!(rig.agents.sessions(), 3, "a Thread for each, and no more");
    assert!(a_native != b_native && b_native != c_native && a_native != c_native);
    assert_eq!(rig.op(&c).place.is_some(), edits, "a task that changes files works in a Worktree of its own");
    assert!(rig.op(&a).place.is_none() && rig.op(&b).place.is_none());

    // The second one asks which parser is meant. Only the conversation that handed it out sees the question, and the others go on.
    let route = rig.asking(&b_native, "req-1", AskKind::Question);
    let conversation = parent("parent-1");
    assert_eq!(rig.book().questions_for(&conversation), vec![route.clone()]);
    assert!(rig.book().questions_for(&parent("parent-2")).is_empty());
    assert_eq!((rig.op(&a).phase, rig.op(&b).phase, rig.op(&c).phase), (Phase::Running, Phase::NeedsAnswer, Phase::Running));
    let reply = Say { id: &b, by: Actor::Parent(&conversation), request: "req-1", seq: route.seq, text: "the one in src/parser" };
    assert_eq!(rig.dispatcher("run-a").answer(&reply, &rig.here()).unwrap(), Answered::Sent);
    assert_eq!(rig.agents.answers().len(), 1);
    assert_eq!(rig.op(&b).phase, Phase::Running);

    // They end in another order than they began, one of them with an error, and each is told once, to the conversation that handed it out.
    assert!(matches!(end(&rig, "run-a", &c_native, Ending::Done, "the edits are made in the Worktree"), Told::Delivered { .. }));
    assert!(matches!(end(&rig, "run-a", &a_native, Ending::Failed, ""), Told::Delivered { .. }));
    assert!(matches!(end(&rig, "run-a", &b_native, Ending::Done, "the parser is checked"), Told::Delivered { .. }));
    let heard = rig.parent.heard();
    assert_eq!(heard.iter().map(|one| one.key.clone()).collect::<Vec<_>>(), vec![c.report_key(0), a.report_key(0), b.report_key(0)]);
    assert!(heard.iter().all(|one| one.to == "parent-1"));
    for (id, outcome) in [(&a, Outcome::Failed), (&b, Outcome::Done), (&c, Outcome::Done)] {
        let task = rig.op(id);
        assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(outcome)));
        assert!(matches!(task.delivery, Delivery::Delivered { .. }));
    }
    assert_eq!((rig.agents.sessions(), rig.agents.messages().len(), rig.agents.stops().len()), (3, 0, 0), "nothing was started, written to or stopped to tell a result");

    // A restart finds everything as it was, tells nothing again, and a second handle on the file reads the very same tasks.
    let before = rig.book();
    assert_eq!(rig.dispatcher("run-b").restore().unwrap(), Default::default());
    assert_eq!(rig.dispatcher("run-b").deliver_owed().unwrap(), Sweep::default());
    assert_eq!(rig.book().all(), before.all());
    let reopened = Tasks::at(rig.world.tasks_file.clone());
    assert_eq!(reopened.read().all(), before.all());
    assert_eq!(rig.parent.heard().len(), 3);
}

#[test]
fn a_task_that_is_stopped_is_gone_on_with_while_its_sibling_ends_and_one_that_is_let_go_of_owes_nothing() {
    let rig = Rig::new("scene-cancel");
    let (x, x_native) = hand(&rig, "run-a", "press-x", Access::Read);
    let (y, y_native) = hand(&rig, "run-a", "press-y", Access::Read);
    let (z, z_native) = hand(&rig, "run-a", "press-z", Access::Read);
    let conversation = parent("parent-1");

    // The conversation that handed the work out stops one task: that Thread and no other.
    assert_eq!(rig.dispatcher("run-a").stop(&x, Actor::Parent(&conversation)).unwrap(), Stopped::Now);
    assert_eq!(rig.agents.stops(), vec![x_native.clone()]);
    assert_eq!((rig.op(&x).phase, rig.op(&y).phase, rig.op(&z).phase), (Phase::Interrupted, Phase::Running, Phase::Running));
    assert_eq!(rig.agents.standing(&y_native), Some(Standing::Live));

    // A task of another conversation cannot stop it.
    let stranger = parent("parent-2");
    assert!(matches!(rig.dispatcher("run-a").stop(&y, Actor::Parent(&stranger)).unwrap_err(), Refused::ForeignThread));

    // The sibling ends on its own and is told; nothing is told for the one that was stopped.
    assert!(matches!(end(&rig, "run-a", &y_native, Ending::Done, "the second is checked"), Told::Delivered { .. }));
    assert_eq!(rig.parent.heard().len(), 1);
    assert!(rig.op(&x).report.is_none());

    // Another is stopped and let go of: it ends with no result owed, and what it did stays in its Thread.
    rig.dispatcher("run-a").stop(&z, Actor::Person).unwrap();
    rig.dispatcher("run-a").give_up(&z, Actor::Person).unwrap();
    let task = rig.op(&z);
    assert_eq!((task.phase, task.outcome, task.reason), (Phase::Ended, Some(Outcome::Stopped), None));
    assert!(task.report.is_none() && !task.owes_delivery() && task.child.as_ref().map(|one| one.native.as_str()) == Some(z_native.as_str()));
    assert!(matches!(rig.dispatcher("run-a").deliver(&z).unwrap_err(), Refused::Fault(Fault::Phase { .. })));

    // The first is gone on with, in the Thread it had, from where it stopped, and its result is told once like any other.
    assert_eq!(rig.agents.standing(&x_native), Some(Standing::Resting(Some("stopped part of the way".to_string()))));
    let carry_on = FollowUp { id: &x, by: Actor::Parent(&conversation), press: "f-1", text: "carry on from where you stopped" };
    assert_eq!(rig.dispatcher("run-a").follow_up(&carry_on, &rig.here()).unwrap(), Followed::Sent { seq: 1 });
    assert_eq!((rig.op(&x).phase, rig.agents.sessions()), (Phase::Running, 3), "the same Thread, not a new one");
    assert!(matches!(end(&rig, "run-a", &x_native, Ending::Done, "the first is checked after all"), Told::Delivered { .. }));
    let heard = rig.parent.heard();
    assert_eq!(heard.iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), vec!["the second is checked", "the first is checked after all"]);
    assert_eq!(rig.agents.stops().len(), 2, "only the two that were addressed");
    assert_eq!(rig.agents.standing(&y_native), Some(Standing::Live), "and the sibling's Thread was never touched");
}

#[test]
fn a_start_that_fails_waits_and_is_tried_again_and_a_start_that_cannot_be_proven_is_never_repeated() {
    let rig = Rig::new("scene-failed");
    rig.agents.script([Reply::Nothing("the agent is busy"), Reply::Thread, Reply::LostBefore("the connection broke")]);
    let first = case(&rig.world, "press-1");
    let held = rig.dispatcher("run-a").hand_out(&first.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!(held.phase, Phase::Waiting);
    assert!(matches!(held.held, Some(Refused::NotStarted(_))), "{held:?}");
    assert_eq!(rig.agents.sessions(), 0, "a start that was refused for certain made nothing");

    // The same press again is the same task, tried once more under a key of its own.
    let again = rig.dispatcher("run-a").hand_out(&first.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!((again.id.clone(), again.fresh, again.phase), (held.id.clone(), false, Phase::Running));
    let keys: Vec<String> = rig.agents.seen().into_iter().map(|ask| ask.key).collect();
    assert_eq!(keys, vec![held.id.key(1), held.id.key(2)]);
    let native = again.native.clone().unwrap();

    // Its Thread fails: the blocker is told once, and the task can still be gone on with in that Thread.
    assert!(matches!(end(&rig, "run-a", &native, Ending::Failed, "the tests cannot be run here"), Told::Delivered { .. }));
    assert_eq!(rig.op(&held.id).outcome, Some(Outcome::Failed));
    assert!(matches!(end(&rig, "run-b", &native, Ending::Failed, "again"), Told::Already { .. }));
    assert_eq!(rig.parent.heard().len(), 1);

    // A start whose answer is lost makes the task not sure; asking again by the same press starts nothing, and a person settles it.
    let second = case(&rig.world, "press-2");
    let lost = rig.dispatcher("run-a").hand_out(&second.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!(lost.phase, Phase::Uncertain);
    assert!(matches!(lost.held, Some(Refused::Unproven(_))), "{lost:?}");
    let sessions = rig.agents.sessions();
    for run in ["run-a", "run-b"] {
        let once_more = rig.dispatcher(run).hand_out(&second.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert_eq!((once_more.id.clone(), once_more.phase, once_more.held.clone()), (lost.id.clone(), Phase::Uncertain, None), "no second try by itself");
    }
    assert_eq!(rig.agents.sessions(), sessions);
    assert_eq!(rig.op(&lost.id).reason, Some(Reason::StartUnproven));
}

#[test]
fn after_a_restart_a_thread_that_is_gone_is_interrupted_and_a_question_that_a_session_holds_is_still_answered() {
    let rig = Rig::new("scene-restored");
    let (p, p_native) = hand(&rig, "run-a", "press-p", Access::Read);
    let (q, q_native) = hand(&rig, "run-a", "press-q", Access::Read);
    let (r, r_native) = hand(&rig, "run-a", "press-r", Access::Read);
    let route = rig.asking(&p_native, "req-1", AskKind::Question);
    assert!(rig.agents.holds(&p_native, "req-1"));
    // While Cursio was not looking, the provider forgot one Thread and another came to rest.
    rig.agents.set(&q_native, Standing::Gone);
    rig.agents.set(&r_native, Standing::Resting(Some("all of it is checked".to_string())));
    rig.parent.close("parent-1", true);

    let restored = rig.dispatcher("run-b").restore().unwrap();
    assert_eq!(restored.gone, vec![q.clone()]);
    assert_eq!((rig.op(&q).phase, rig.op(&q).reason), (Phase::Interrupted, Some(Reason::Gone)));
    assert_eq!(rig.op(&p).phase, Phase::NeedsAnswer, "a question that is open stays open");
    assert_eq!(rig.op(&r).phase, Phase::Running, "a Thread at rest is not an end that was heard");
    assert!(rig.agents.holds(&p_native, "req-1"), "the session that is held was not touched");
    assert_eq!(rig.book().questions_for(&parent("parent-1")), vec![route.clone()]);

    // The stale one cannot be gone on with and is let go of: nothing is owed for it.
    let carry_on = FollowUp { id: &q, by: Actor::Person, press: "f-1", text: "carry on" };
    assert!(matches!(rig.dispatcher("run-b").follow_up(&carry_on, &rig.here()).unwrap_err(), Refused::NoThread));
    rig.dispatcher("run-b").give_up(&q, Actor::Person).unwrap();
    assert_eq!((rig.op(&q).phase, rig.op(&q).outcome), (Phase::Ended, Some(Outcome::Failed)));

    // The question reaches the exact request that waits for it, after the restart, and the Thread goes on and ends.
    let reply = Say { id: &p, by: Actor::Person, request: "req-1", seq: route.seq, text: "the one in src/parser" };
    assert_eq!(rig.dispatcher("run-b").answer(&reply, &rig.here()).unwrap(), Answered::Sent);
    assert_eq!(rig.agents.answers().iter().map(|given| (given.native.clone(), given.request.clone())).collect::<Vec<_>>(), vec![(p_native.clone(), "req-1".to_string())]);

    // The two that ended are owed to a conversation that is closed: they are kept, and told once when it is open.
    assert!(matches!(end(&rig, "run-b", &p_native, Ending::Done, "the parser is checked"), Told::Waiting { .. }));
    assert!(matches!(end(&rig, "run-b", &r_native, Ending::Done, "all of it is checked"), Told::Waiting { .. }));
    assert!(rig.parent.heard().is_empty());
    rig.parent.close("parent-1", false);
    let sweep = rig.dispatcher("run-c").deliver_owed().unwrap();
    assert_eq!(sweep.delivered.len(), 2, "{sweep:?}");
    assert_eq!(rig.dispatcher("run-c").deliver_owed().unwrap(), Sweep::default());
    assert_eq!(rig.parent.heard().len(), 2);
    assert!(rig.op(&q).report.is_none() && !rig.op(&q).owes_delivery(), "nothing is owed for a task that was let go of");
}
