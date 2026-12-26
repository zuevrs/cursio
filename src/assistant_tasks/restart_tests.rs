//! Recovery across run boundaries, with the same persisted tasks and provider sessions.

use super::super::answer::{Answered, Reply as Answer};
use super::super::deliver::Ending;
use super::super::fakes::{Reply, Rig, commit_repo, trees_of};
use super::super::fixtures::{child, edits};
use super::super::phase::Phase;
use super::super::record::AskKind;
use super::super::recover::Choice;
use super::super::report::End;
use super::super::steer::{Actor, FollowUp, Followed};

#[test]
fn an_unconfirmed_stop_resumes_only_questions_that_are_still_live() {
    let rig = Rig::new("restart-open");
    let (id, native) = rig.running("first");
    let (other, sibling) = rig.running("second");
    let route = rig.asking(&native, "7", AskKind::Question);
    rig.asking(&sibling, "7", AskKind::Question);
    rig.agents.script_stop([Reply::LostBefore("offline"), Reply::LostBefore("offline")]);
    let first = rig.dispatcher("first");
    for task in [&id, &other] {
        first.stop(task, Actor::Person).unwrap_err();
        assert_eq!(rig.op(task).phase, Phase::Uncertain);
    }

    let next = rig.dispatcher("second");
    assert_eq!(next.restore().unwrap().unsure.len(), 2);
    next.question_closed(&child(&sibling), "7").unwrap();
    for task in [&id, &other] {
        next.reconcile(task, Choice::StillRunning).unwrap();
        next.reconcile(task, Choice::StillRunning).unwrap();
    }
    assert_eq!(rig.op(&other).phase, Phase::Running);
    assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer);
    assert_eq!(rig.asking(&native, "7", AskKind::Question), route);
    let answer = Answer { id: &id, by: Actor::Person, request: "7", seq: route.seq, text: "first" };
    assert_eq!(next.answer(&answer, &rig.here()).unwrap(), Answered::Sent);
    let again = rig.dispatcher("third");
    again.restore().unwrap();
    assert_eq!(again.answer(&answer, &rig.here()).unwrap(), Answered::Already);
    assert_eq!(rig.op(&id).phase, Phase::Running);
    assert_eq!(rig.agents.answers().len(), 1);
    assert_eq!(rig.agents.answers()[0].native, native);
}

#[test]
fn sibling_retries_keep_their_own_worktrees_and_results() {
    let rig = Rig::new("restart-siblings");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is unavailable");
        return;
    }
    let left = rig.waiting_as(&edits(&rig.world, "left"));
    let right = rig.waiting_as(&edits(&rig.world, "right"));
    rig.agents.script([Reply::Nothing("offline"), Reply::LostAfter("disconnected")]);
    let first = rig.dispatcher("first");
    first.dispatch(&left, &rig.here()).unwrap_err();
    first.dispatch(&right, &rig.here()).unwrap_err();
    let seen = rig.agents.seen();
    assert_ne!(seen[0].folder, seen[1].folder);
    let next = rig.dispatcher("second");
    assert_eq!(next.restore().unwrap().adopted, vec![right.clone()]);
    next.dispatch(&right, &rig.here()).unwrap();
    next.dispatch(&left, &rig.here()).unwrap();
    let attempts = rig.agents.seen();
    assert_eq!(attempts.len(), 3);
    assert_eq!(attempts[2].folder, seen[0].folder);
    assert_eq!(trees_of(&rig.world.root), 3);

    rig.parent.script([Reply::LostAfter("receipt lost"), Reply::Nothing("closed")]);
    for id in [&right, &left] {
        let native = rig.op(id).child.unwrap().native;
        next.finished(&child(&native), &End { how: Ending::Done, words: id.as_str() }).unwrap();
    }
    let third = rig.dispatcher("third");
    assert_eq!(third.restore().unwrap().delivered, vec![right.clone()]);
    assert_eq!(third.deliver_owed().unwrap().delivered, vec![left.clone()]);
    third.restore().unwrap();
    third.deliver_owed().unwrap();
    let before = rig.op(&right);
    let sibling = rig.op(&left);
    let spent = rig.authority.spent();
    let ask = FollowUp { id: &right, by: Actor::Person, press: "review", text: "check the existing change" };
    assert!(matches!(third.follow_up(&ask, &rig.here()), Ok(Followed::Sent { .. })));
    let fourth = rig.dispatcher("fourth");
    fourth.restore().unwrap();
    assert!(matches!(fourth.follow_up(&ask, &rig.here()), Ok(Followed::Already { .. })));
    let resumed = rig.op(&right);
    assert_eq!(resumed.child, before.child);
    assert_eq!(resumed.place, before.place);
    assert_eq!(resumed.grant, before.grant);
    assert_eq!(resumed.round, 1);
    assert!(resumed.report.is_none() && resumed.outcome.is_none());
    assert_eq!(rig.op(&left), sibling);
    assert_eq!(rig.agents.messages().len(), 1);
    assert_eq!(rig.agents.seen().len(), 3);
    assert_eq!(rig.authority.spent(), spent);
    assert_eq!(trees_of(&rig.world.root), 3);

    let heard = rig.parent.heard();
    assert_eq!(heard.len(), 2);
    for (notice, id) in heard.iter().zip([right, left]) {
        assert_eq!(notice.key, id.report_key(0));
        assert_eq!(notice.text, id.as_str());
    }
}

#[test]
fn a_late_stop_lookup_cannot_confirm_a_different_attempt() {
    let rig = Rig::new("restart-stop-retry");
    let (id, _) = rig.running("first");
    let claim = |run| {
        rig.world.tasks.change(|book, now| book.claim_stop(&id, run, now)).unwrap();
    };
    claim("first");
    let snapshot = rig.op(&id);
    claim("second");
    let current = rig.op(&id);
    assert_ne!(snapshot.stopping, current.stopping);

    let mut stopped = Vec::new();
    let next = rig.dispatcher("second");
    next.change_once(&snapshot, &mut stopped, |book, id, now| book.stopped(id, now)).unwrap();
    assert!(stopped.is_empty());
    assert_eq!(rig.op(&id), current);
    next.change_once(&current, &mut stopped, |book, id, now| book.stopped(id, now)).unwrap();
    assert_eq!(stopped, vec![id.clone()]);
    assert_eq!(rig.op(&id).phase, Phase::Interrupted);
}

#[test]
fn an_answer_in_flight_during_a_stop_needs_proof_before_retry() {
    let rig = Rig::new("restart-answer-stop");
    let (id, native) = rig.running("first");
    rig.asking(&native, "7", AskKind::Question);
    rig.world.tasks.change(|book, now| book.claim_answer(&id, "first", "person", "7", 1, "digest", now)).unwrap();
    rig.agents.script_stop([Reply::LostBefore("offline")]);
    rig.dispatcher("first").stop(&id, Actor::Person).unwrap_err();

    let next = rig.dispatcher("second");
    assert_eq!(next.restore().unwrap().unanswered, vec![id.clone()]);
    next.reconcile(&id, Choice::StillRunning).unwrap();
    let answer = Answer { id: &id, by: Actor::Person, request: "7", seq: 1, text: "first" };
    next.answer(&answer, &rig.here()).unwrap_err();
    assert!(rig.agents.answers().is_empty());
    assert!(next.restore().unwrap().unanswered.is_empty());
    next.settle_answer(&id, "7", 1, false).unwrap();
    assert_eq!(next.answer(&answer, &rig.here()).unwrap(), Answered::Sent);
    assert_eq!(rig.agents.answers().len(), 1);
}

#[test]
fn an_unreachable_executor_after_a_cancel_stays_unconfirmed_until_seen() {
    use super::super::fakes::Standing;
    let rig = Rig::new("restart-unreachable");
    let (id, native) = rig.running("first");
    rig.world.tasks.change(|book, now| book.claim_stop(&id, "first", now)).unwrap();
    rig.agents.blind(true);
    for run in ["second", "third"] {
        assert_eq!(rig.dispatcher(run).restore().unwrap().unsure, vec![id.clone()]);
        assert_eq!(rig.op(&id).phase, Phase::Uncertain);
        assert!(rig.op(&id).report.is_none());
    }
    rig.agents.blind(false);
    rig.agents.set(&native, Standing::Resting(Some("partial".into())));
    assert_eq!(rig.dispatcher("fourth").restore().unwrap().stopped, vec![id.clone()]);
    assert_eq!(rig.op(&id).phase, Phase::Interrupted);
    assert!(rig.op(&id).report.is_none());
    assert!(rig.agents.stops().is_empty() && rig.agents.messages().is_empty());
}

#[test]
fn a_previous_start_cannot_adopt_a_thread_for_a_retry() {
    use super::super::limits::Limits;
    use super::super::ports::Found;
    let rig = Rig::new("restart-old-key");
    let id = rig.waiting("first");
    let claim = |run| {
        rig.world.tasks.change(|book, now| book.claim(&id, run, &Limits::default(), now)).unwrap();
    };
    claim("first");
    let snapshot = rig.op(&id);
    let next = rig.dispatcher("second");
    next.restore().unwrap();
    next.reconcile(&id, Choice::NotStarted).unwrap();
    claim("second");
    let current = rig.op(&id);
    let mut done = super::Restored::default();
    next.settle(&snapshot, Found::Live { native: "old".into() }, &mut done).unwrap();
    next.settle(&snapshot, Found::Unknown, &mut done).unwrap();
    assert_eq!(done, super::Restored::default());
    assert_eq!(rig.op(&id), current);
    assert!(rig.agents.seen().is_empty());
}
