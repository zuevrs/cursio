//! Open the task file again at each durable boundary. The clock deliberately
//! stands still: neither a claim nor the order of its replies is a timestamp.

use super::super::deliver::Ending;
use super::super::fakes::Rig;
use super::super::fixtures::{child, draft};
use super::super::limits::Limits;
use super::super::phase::{Phase, Reason};
use super::super::record::{Child, Delivery, Operation};
use super::super::report::End;
use super::super::store::Tasks;
use super::Decision;
use crate::assistants::id::{AssistantId, BindingId, ProjectId};

fn reopen(rig: &Rig) -> Tasks {
    Tasks::at(rig.world.tasks_file.clone()).with_clock(|| 1_000)
}

fn confirm(tasks: &Tasks, seen: &Operation, decision: Decision) {
    tasks.change(|book, now| book.confirm_recovery(seen, &seen.owner, &seen.project, decision, now)).unwrap();
}

#[test]
fn an_old_acknowledgement_cannot_reopen_a_result_or_stop_in_the_same_second() {
    let rig = Rig::new("same-second");
    let (id, native) = rig.running("first");
    let (other, _) = rig.running("second");
    for task in [&id, &other] {
        reopen(&rig).change(|book, now| book.claim_follow(task, "before", "inspect", "Inspect the boundary", now)).unwrap();
    }
    reopen(&rig).change(|book, now| book.finish(&id, Ending::Done, "saved", now, None)).unwrap();
    reopen(&rig).change(|book, now| book.claim_delivery(&id, "sender", now)).unwrap();
    reopen(&rig).change(|book, now| book.delivered(&id, "receipt", now)).unwrap();
    reopen(&rig).change(|book, now| book.claim_stop(&other, "before", now)).unwrap();
    reopen(&rig).change(|book, now| book.stopped(&other, now)).unwrap();
    let before = rig.op(&id);
    let next = rig.dispatcher("after");
    next.restore_window().unwrap();
    for task in [&id, &other] {
        reopen(&rig).change(|book, now| book.settle_follow(task, "after", "inspect", true, now)).unwrap();
    }
    let after = rig.op(&id);
    assert_eq!((after.phase, after.round, after.report, after.delivery), (Phase::Ended, before.round, before.report, before.delivery));
    assert_eq!(rig.op(&other).phase, Phase::Interrupted);
    // A real, subsequent message retains the right to resume across a crash.
    reopen(&rig).change(|book, now| book.claim_follow(&id, "after", "more", "Check another edge", now)).unwrap();
    let later = rig.dispatcher("later");
    later.restore_window().unwrap();
    later.settle_follow(&id, "more", true).unwrap();
    later.settle_follow(&id, "more", true).unwrap();
    assert_eq!(rig.op(&id).round, 1);
    assert!(later.finished_for(&child(&native), &id.report_key(0), &End { how: Ending::Done, words: "late" }).is_err());
    assert_eq!(rig.op(&id).phase, Phase::Running);
    assert!(rig.agents.messages().is_empty() && rig.parent.heard().is_empty());
}

fn local_claim(rig: &Rig, press: &str) -> super::super::id::OperationId {
    let mut offer = draft(press);
    offer.account.clear();
    offer.caller.binding = BindingId::fresh(|_| false);
    let id = reopen(rig).change(|book, now| book.propose(offer, &Limits::default(), now)).unwrap().id;
    reopen(rig).change(|book, now| book.approve(&id, &format!("approval-{id}"), now)).unwrap();
    reopen(rig).change(|book, now| book.claim(&id, "before", &Limits::default(), now)).unwrap();
    id
}

#[test]
fn review_is_bound_to_the_project_and_the_exact_attempt_and_never_dispatches() {
    let rig = Rig::new("restart-review");
    let id = local_claim(&rig, "signed");
    let waiting = rig.op(&id);
    let sibling = local_claim(&rig, "other-approval");
    let next = rig.dispatcher("review");
    next.restore_window().unwrap();
    let seen = rig.op(&id);
    assert_eq!(seen.phase, Phase::Uncertain);
    let unchanged = rig.op(&sibling);
    assert_ne!(unchanged.grant, seen.grant);
    let wrong = AssistantId::fresh(|key| key == &seen.owner).unwrap();
    let elsewhere = ProjectId::of("", &rig.world.root.join("different"));
    for (owner, project) in [(&wrong, &seen.project), (&seen.owner, &elsewhere)] {
        assert!(reopen(&rig).change(|book, now| book.confirm_recovery(&seen, owner, project, Decision::Review, now)).is_err());
    }
    confirm(&reopen(&rig), &seen, Decision::Review);
    let ready = rig.op(&id);
    assert_eq!((ready.phase, ready.grant, ready.digest), (Phase::Waiting, waiting.grant, waiting.digest));
    assert!(ready.start.is_none());
    next.restore_window().unwrap();
    assert!(rig.agents.seen().is_empty());
    let attempt = reopen(&rig).change(|book, now| book.claim(&id, "manual", &Limits::default(), now)).unwrap();
    assert_ne!(attempt.key, seen.start.as_ref().unwrap().key);
    rig.dispatcher("again").restore_window().unwrap();
    assert!(reopen(&rig).change(|book, now| book.confirm_recovery(&seen, &seen.owner, &seen.project, Decision::Abandon, now)).is_err());
    assert_eq!(rig.op(&id).start.unwrap().key, attempt.key);
    assert_eq!(rig.op(&sibling), unchanged);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn a_quiet_replay_cannot_confirm_a_stop_and_a_late_start_cannot_replace_the_child() {
    use super::super::fakes::Standing;
    let rig = Rig::new("restart-quiet-stop");
    let (id, native) = rig.running("cancel");
    rig.agents.set(&native, Standing::Resting(None));
    reopen(&rig).change(|book, now| book.claim_stop(&id, "cut", now)).unwrap();
    for run in ["second", "third"] {
        rig.dispatcher(run).restore_window().unwrap();
        assert_eq!(rig.op(&id).reason, Some(Reason::StopUnproven));
    }
    let seen = rig.op(&id);
    assert!(reopen(&rig).change(|book, now| book.started(&id, Child { native: "wrong".into(), started: now }, now)).is_err());
    assert_eq!(rig.op(&id), seen);
    rig.dispatcher("next").reconcile(&id, super::Choice::StillRunning).unwrap();
    assert_eq!(rig.op(&id).child.unwrap().native, native);
    assert!(rig.agents.stops().is_empty());
    let missing = local_claim(&rig, "absent");
    let child = Child { native: "local-session".into(), started: 750 };
    reopen(&rig).change(|book, now| book.started(&missing, child, now)).unwrap();
    let working = rig.op(&missing);
    let mut elsewhere = working.clone();
    elsewhere.host = "external".into();
    assert!(!Decision::Missing.available(&elsewhere));
    assert!(reopen(&rig).change(|book, now| book.confirm_recovery(
        &elsewhere, &working.owner, &working.project, Decision::Missing, now,
    )).is_err());
    confirm(&reopen(&rig), &working, Decision::Missing);
    assert!(reopen(&rig).change(|book, now| book.confirm_recovery(&seen, &seen.owner, &seen.project, Decision::Stopped, now)).is_err());
    assert_eq!(rig.op(&missing).reason, Some(Reason::Gone));
    assert!(rig.op(&missing).report.is_none());
}

#[test]
fn reopening_after_each_result_write_delivers_only_once() {
    let rig = Rig::new("restart-committed");
    let (id, native) = rig.running("result");
    let starts = rig.agents.seen().len();
    reopen(&rig).change(|book, now| book.finish(&id, Ending::Done, "saved", now, None)).unwrap();
    rig.dispatcher("before-claim").restore_window().unwrap();
    reopen(&rig).change(|book, now| book.claim_delivery(&id, "first", now)).unwrap();
    rig.dispatcher("before-row").restore_window().unwrap();
    assert_eq!(rig.op(&id).delivery, Delivery::Owed);
    // The row reached the window but its receipt never reached the book.
    use super::super::deliver::DeliveryClaim;
    use super::super::ports::{Notice, Parent};
    let claim = reopen(&rig).change(|book, now| book.claim_delivery(&id, "row", now)).unwrap();
    let DeliveryClaim::Tell(notice) = claim else { panic!("no delivery claim") };
    let report = &notice.report;
    rig.parent.tell(&Notice {
        to: &notice.to, task: &notice.task, title: &notice.title, key: &notice.key, kind: report.kind,
        text: &report.text, cut: report.cut, link: &report.link,
    }).unwrap();
    assert_eq!(rig.parent.heard().len(), 1);
    let end = End { how: Ending::Done, words: "different" };
    for run in ["replay", "restart", "reopen"] {
        let next = rig.dispatcher(run);
        next.restore_window().unwrap();
        assert!(!next.finished_for(&child(&native), &id.report_key(0), &end).unwrap().fresh);
        next.deliver_owed().unwrap();
        assert!(matches!(rig.op(&id).delivery, Delivery::Delivered { .. }));
    }
    assert_eq!(rig.parent.heard().len(), 1);
    assert_eq!(rig.parent.heard()[0].key, id.report_key(0));
    assert_eq!(rig.agents.seen().len(), starts);
}

#[test]
fn a_new_interruption_in_the_same_round_invalidates_an_older_resume_claim() {
    let rig = Rig::new("recovery-round");
    let (id, _) = rig.running("handover");
    reopen(&rig).change(|book, now| book.lost(&id, now)).unwrap();
    for press in ["older", "newer"] {
        reopen(&rig).change(|book, now| book.claim_follow(&id, press, press, "Check the output", now)).unwrap();
        rig.dispatcher("reopen").restore_window().unwrap();
    }
    reopen(&rig).change(|book, now| book.settle_follow(&id, "manual", "newer", true, now)).unwrap();
    assert_eq!(rig.op(&id).phase, Phase::Running);
    reopen(&rig).change(|book, now| book.lost(&id, now)).unwrap();
    reopen(&rig).change(|book, now| book.settle_follow(&id, "manual", "older", true, now)).unwrap();
    assert_eq!(rig.op(&id).phase, Phase::Interrupted);
    assert!(rig.agents.messages().is_empty());
}

#[test]
fn the_same_restart_recovers_each_pending_write_and_never_approves_a_request() {
    use super::super::ask::Question;
    use super::super::record::{AskKind, AskState, Kind};

    let rig = Rig::new("restart-open-question");
    let (id, native) = rig.running("verify");
    reopen(&rig).change(|book, now| book.claim_follow(&id, "old", "message", "Inspect it", now)).unwrap();
    let question = Question { request: "path", text: "Which folder?", kind: AskKind::Question, until: None };
    reopen(&rig).change(|book, now| book.raise(&id, &question, now)).unwrap();
    let seq = rig.op(&id).asks[0].seq;
    let digest = crate::sha256::hex(b"folder");
    reopen(&rig).change(|book, now| book.claim_answer(&id, "old", "person", "path", seq, &digest, now)).unwrap();
    reopen(&rig).change(|book, now| book.claim_stop(&id, "old", now)).unwrap();
    let next = rig.dispatcher("new");
    let pass = next.restore_window().unwrap();
    assert_eq!(pass.unsent, vec![id.clone()]);
    assert_eq!(pass.unanswered, vec![id.clone()]);
    assert_eq!(pass.unsure, vec![id.clone()]);
    assert_eq!(rig.op(&id).reason, Some(Reason::StopUnproven));
    assert!(matches!(rig.op(&id).asks[0].state, AskState::Unproven { .. }));
    let end = End { how: Ending::Done, words: "draft" };
    next.finished_for(&child(&native), &id.report_key(0), &end).unwrap();
    assert_eq!(rig.op(&id).report.unwrap().kind, Kind::Blocker);
    rig.dispatcher("other").restore_window().unwrap();
    assert!(rig.agents.answers().is_empty() && rig.agents.messages().is_empty() && rig.agents.stops().is_empty());
}

#[test]
fn a_foreign_start_key_and_a_different_binding_cannot_confirm_the_attempt() {
    let rig = Rig::new("recover-identity");
    let id = local_claim(&rig, "initial");
    let peer = local_claim(&rig, "peer");
    rig.dispatcher("reopen").restore_window().unwrap();
    let seen = rig.op(&id);
    let sibling = rig.op(&peer);
    let mut invalid = seen.clone();
    invalid.start = sibling.start.clone();
    assert!(!Decision::Review.available(&invalid));
    assert!(!Decision::Abandon.available(&invalid));
    let mut stale = seen.clone();
    stale.caller.binding = BindingId::fresh(|id| Some(id) == seen.caller.binding.as_ref());
    let tasks = reopen(&rig);
    let revision = tasks.read().revision();
    assert!(tasks.change(|book, now| book.confirm_recovery(
        &stale, &seen.owner, &seen.project, Decision::Abandon, now,
    )).is_err());
    assert_eq!(tasks.read().revision(), revision);
    confirm(&tasks, &seen, Decision::Abandon);
    rig.dispatcher("after").restore_window().unwrap();
    assert_eq!(rig.op(&id).phase, Phase::Ended);
    assert!(rig.op(&id).report.is_none());
    assert_eq!(rig.op(&peer), sibling);
    assert!(rig.agents.seen().is_empty());
}

#[test]
fn the_same_conversation_cannot_inherit_a_worker_after_rebinding() {
    use crate::assistants::{agent::Part, binding::{Binding, Identity}};
    let rig = Rig::new("recover-supervisor");
    let id = local_claim(&rig, "review");
    let mut task = rig.op(&id);
    let mut binding = Binding {
        id: task.caller.binding.clone().unwrap(), generation: 1, part: Part::Talks, project: task.project.clone(),
        who: Identity { host: task.caller.host.clone(), agent: task.caller.agent.clone(), account: task.account.clone() },
        conversation: Some(task.caller.thread.clone()), tasks: Vec::new(), made: task.made, retired: None,
    };
    assert!(super::supervised_by(&task, &task.owner, &binding));
    let foreign = AssistantId::fresh(|id| id == &task.owner).unwrap();
    assert!(!super::supervised_by(&task, &foreign, &binding));
    binding.part = Part::Works;
    assert!(!super::supervised_by(&task, &task.owner, &binding));
    binding.part = Part::Talks;
    binding.id = BindingId::fresh(|id| Some(id) == task.caller.binding.as_ref()).unwrap();
    assert!(!super::supervised_by(&task, &task.owner, &binding));
    task.caller.binding = None;
    assert!(!super::supervised_by(&task, &task.owner, &binding));
}
