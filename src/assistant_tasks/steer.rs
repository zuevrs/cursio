//! Sending more to the Thread that a task already has, and stopping the work of one task: the two things that are done to a task after it started, each to that task alone.
//!
//! A follow-up goes to the task's own Thread through the same door (`Starter::follow_up`), never to a new Thread and never to a new Worktree. A stop cancels the work of the addressed
//! Thread (`Starter::stop`) and nothing else: the other tasks of the same assistant go on, and what the stopped one wrote, its Worktree and everything in it stay as they are, so that
//! whatever it changed can still be reviewed. Both are asked by a person or by the Thread that handed the task out, and by no other Thread: a task's own Thread, or a sibling's, may do
//! neither to another task.
//!
//! A follow-up asks every rule of a start again (a grant that was taken back stops it too). A stop asks only who is asking and where the Thread is: it is never held up by a grant that ran
//! out, a budget that is spent or an account that changed, because stopping is how those are made to matter.

use super::Fault;
use super::dispatch::Dispatcher;
use super::dispatch::Here;
use super::follow::StopClaim;
use super::follow::Claim;
use super::id::OperationId;
use super::phase::Phase;
use super::ports::{Failed, StopRequest};
use super::ports::{Found, FollowUpRequest};
use super::record::{Caller, Operation};
use super::record::FollowState;
use super::refusal::Refused;
use std::path::Path;

/// Who asks for a follow-up or a stop.
#[derive(Clone, Copy, Debug)]
pub enum Actor<'a> {
    /// A person, in the window.
    Person,
    /// A Thread: it may steer a task only if it is the very Thread that handed the task out.
    Parent(&'a Caller),
}

impl Actor<'_> {
    pub(super) fn may_steer(self, task: &Operation) -> bool {
        match self {
            Actor::Person => true,
            Actor::Parent(caller) => caller == &task.caller,
        }
    }
}

/// A restored result may be quoted only in the conversation that received
/// this exact round. The window also checks the live binding and the grant.
impl Operation {
    pub(crate) fn follow_result(&self, thread: &str, key: &str) -> Option<&super::record::Report> {
        use super::record::{Delivery, Kind};

        let report = self.report.as_ref()?;
        (self.phase == super::phase::Phase::Ended && matches!(self.delivery, Delivery::Delivered { .. })
            && report.kind == Kind::Result && self.id.report_key(self.round) == key
            && !thread.is_empty() && thread == self.caller.thread && self.caller.binding.is_some()
            && !self.asks.iter().any(|ask| ask.is_live()))
            .then_some(report)
    }
}

/// A message for the Thread of a task.
#[derive(Clone, Copy, Debug)]
pub struct FollowUp<'a> {
    pub id: &'a OperationId,
    pub by: Actor<'a>,
    /// What one press, or one event, of the follow-up is known by: a second one that comes with the same key and the same message is the same follow-up.
    pub press: &'a str,
    pub text: &'a str,
}

/// What a follow-up came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Followed {
    Queued,
    /// The Thread has the message, now.
    Sent { seq: u32 },
    /// The Thread had this very message already (a double press, a duplicate event): nothing was sent.
    Already { seq: u32 },
}

/// What a stop came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// The Thread's work was stopped, now.
    Now,
    /// It had been stopped already.
    Already,
}

impl Dispatcher<'_> {
    /// Sends `ask.text` to the Thread that the task already has, once per press. A task that is running gets the message as its next; one that is interrupted or over is taken up again when the
    /// Thread has it. Where the Thread cannot be shown to be there, or the folder it works in is not, nothing is sent.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn follow_up(&self, ask: &FollowUp<'_>, here: &Here<'_>) -> Result<Followed, Refused> {
        self.send_follow(ask, here, None)
    }

    pub(super) fn send_follow(&self, ask: &FollowUp<'_>, here: &Here<'_>, queued: Option<&Operation>) -> Result<Followed, Refused> {
        let op = self.task(ask.id)?;
        if queued.is_some_and(|expected| expected != &op) { return Err(Fault::NotClaimed(op.id).into()) }
        if !ask.by.may_steer(&op) {
            return Err(Refused::ForeignThread);
        }
        let Some(child) = &op.child else { return Err(Fault::Phase { id: op.id.clone(), phase: op.phase, doing: "followed up" }.into()) };
        let digest = crate::sha256::hex(ask.text.as_bytes());
        if let Some(have) = op.follows.iter().find(|have| have.press == ask.press && have.digest == digest)
            && matches!(have.state, FollowState::Sent { .. })
        {
            return Ok(Followed::Already { seq: have.seq });
        }
        if queued.is_none() && (op.queued() || op.caller.binding.is_some() && matches!(op.phase, Phase::Running | Phase::NeedsAnswer)) {
            return self.queue_follow_up(ask, here);
        }
        if !matches!(op.phase, Phase::Running | Phase::Interrupted | Phase::Ended) {
            return Err(Fault::Phase { id: op.id.clone(), phase: op.phase, doing: "followed up" }.into());
        }
        self.gate(&op, here)?;
        crate::assistant_availability::check(op.owner.as_str()).map_err(Refused::NotStarted)?;
        match self.finder.find(&self.lookup(&op, None, Some(&child.native))) {
            Found::Live { .. } if queued.is_some() => return Ok(Followed::Queued),
            Found::Unknown if queued.is_none() && op.caller.binding.is_some() => return self.queue_follow_up(ask, here),
            Found::Live { native } | Found::Resting { native, .. } if native == child.native => {}
            #[cfg(any(test, not(feature = "gui")))]
            Found::Gone => return Err(Refused::NoThread),
            _ => return Err(Refused::Unasked),
        }
        if let Some(place) = &op.place
            && !super::dispatch::in_scope(&op, Path::new(&place.cwd), false)
        {
            return Err(Refused::Isolation(format!("the Worktree {} that was made for this task is not there any more", place.name)));
        }
        // The finder may have outlived the caller binding or project.
        if !self.return_allowed(&op) {
            return Err(Refused::ForeignThread);
        }
        let sending = match self.tasks.change(|book, now| {
            let current = book.get(ask.id).ok_or_else(|| Fault::Unknown(ask.id.clone()))?;
            // The finder may block while a card is answered or a retry finishes.
            // Revalidate the snapshot that passed the gate under the write lock.
            if !ask.by.may_steer(current) {
                return Err(Fault::Choice("the conversation that handed over this task changed"));
            }
            if current != &op {
                if let Some(have) = current.follows.iter().find(|have| have.press == ask.press && have.digest == digest)
                    && matches!(have.state, FollowState::Sent { .. })
                {
                    return Ok(Claim::Sent { seq: have.seq });
                }
                if let Some(busy) = current.follows.iter().find(|have| have.state == FollowState::Claimed) {
                    return Err(Fault::Following { here: busy.run == self.run });
                }
                return Err(Fault::Phase { id: op.id.clone(), phase: current.phase, doing: "followed up" });
            }
            if queued.is_some() { book.take_carry(&op, ask)? }
            book.claim_follow(ask.id, self.run, ask.press, ask.text, now)
        })? {
            Claim::Sent { seq } => return Ok(Followed::Already { seq }),
            Claim::Send(sending) => sending,
        };
        let request = FollowUpRequest { id: &op.id, key: &sending.key, host: &op.host, account: &op.account, agent: &op.executor.agent, native: &child.native, message: ask.text };
        let reply = self.starter.follow_up(&request);
        self.tasks.change(|book, now| {
            let current = book.get(ask.id).ok_or_else(|| Fault::Unknown(ask.id.clone()))?;
            let Some(slot) = current.follows.iter().position(|have| have.key == sending.key && have.press == ask.press) else {
                return Err(Fault::FollowUnproven);
            };
            // The clock has second precision. A stop or a delivered result can win in the same second.
            if reply.is_ok() && (current.phase != op.phase || current.round != op.round || current.stops != op.stops)
                && matches!(current.follows[slot].state, FollowState::Claimed | FollowState::Unproven { .. })
            {
                let at = book.slot(ask.id)?;
                let one = book.op_mut(at);
                let follow = &mut one.follows[slot];
                follow.state = FollowState::Sent { at: now };
                follow.text = None;
                one.changed = now;
                return Ok(());
            }
            match &reply {
                Ok(()) => book.follow_sent(ask.id, ask.press, now),
                Err(Failed::Nothing(why)) => {
                    book.follow_refused(ask.id, ask.press, why, now)?;
                    if queued.is_some() { book.keep_refused(&op)? }
                    Ok(())
                }
                Err(Failed::Unknown(why)) => book.follow_unproven(ask.id, ask.press, why, now),
            }
        })?;
        match reply {
            Ok(()) => Ok(Followed::Sent { seq: sending.seq }),
            Err(Failed::Nothing(why)) => Err(Refused::NotSent(super::one_line(&why))),
            Err(Failed::Unknown(why)) => Err(Refused::SendUnproven(super::one_line(&why))),
        }
    }

    /// A person says whether a message whose fate could not be proven arrived: it is then settled as said, and the task is taken up again where it was sent.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn settle_follow(&self, id: &OperationId, press: &str, sent: bool) -> Result<(), Refused> {
        self.tasks.change(|book, now| book.settle_follow(id, self.run, press, sent, now))?;
        Ok(())
    }

    /// Stops the work of the task `id`, and of no other. The Thread, what it wrote and the Worktree stay as they are: the task is interrupted, and may be gone on with by a follow-up. A task
    /// that is stopped already is answered so; one that is waiting to start is taken back instead, not stopped.
    pub fn stop(&self, id: &OperationId, by: Actor<'_>) -> Result<Stopped, Refused> {
        let op = self.task(id)?;
        if !by.may_steer(&op) {
            return Err(Refused::ForeignThread);
        }
        let computer = self.starter.computer();
        if computer != op.host {
            return Err(Refused::Elsewhere { approved: op.host.clone(), here: computer.to_string() });
        }
        let Some(child) = &op.child else { return Err(Fault::Phase { id: op.id.clone(), phase: op.phase, doing: "stopped" }.into()) };
        let sending = match self.tasks.change(|book, now| {
            let current = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if current.child != op.child || current.round != op.round || current.follows != op.follows {
                return Err(Fault::StopBusy);
            }
            book.claim_stop(id, self.run, now)
        })? {
            StopClaim::Already => return Ok(Stopped::Already),
            StopClaim::Send(sending) => sending,
        };
        let request = StopRequest { id: &op.id, key: &sending.key, host: &op.host, account: &op.account, agent: &op.executor.agent, native: &child.native };
        let reply = self.starter.stop(&request);
        self.tasks.change(|book, now| book.apply_stop_reply(id, &sending.key, &reply, now))?;
        match reply {
            Ok(()) => Ok(Stopped::Now),
            Err(Failed::Nothing(why)) => {
                Err(Refused::NotStopped(super::one_line(&why)))
            }
            Err(Failed::Unknown(why)) => {
                Err(Refused::StopUnproven(super::one_line(&why)))
            }
        }
    }
}

impl Dispatcher<'_> {
    /// Reconcile the whole live queue in one write. A switch of the front
    /// card does not withdraw another request still present in the Thread.
    pub(crate) fn observe_cards(
        &self,
        id: &OperationId,
        key: &str,
        link: &super::record::Link,
        cards: &[super::ask::Question<'_>],
    ) -> Result<Vec<u32>, Fault> {
        self.tasks.change(|book, now| {
            let at = book.slot(id)?;
            let task = &book.all()[at];
            if task.id.report_key(task.round) != key || !matches!(task.phase, super::phase::Phase::Running | super::phase::Phase::NeedsAnswer) {
                return Ok(Vec::new());
            }
            if task.stopping.is_some() || !book.owns_card(id, link) {
                return Err(Fault::NoQuestion);
            }
            book.sync_cards(id, cards, now)
        })
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;
    use crate::assistant_tasks::ask::Question;
    use crate::assistant_tasks::fakes::Rig;
    use crate::assistant_tasks::fixtures::child;
    use crate::assistant_tasks::record::AskKind;

    #[test]
    fn switching_between_pending_cards_keeps_the_other_sequence_and_retires_only_missing_cards() {
        let rig = Rig::new("card-switch");
        let (id, native) = rig.running("queue");
        let here = child(&native);
        let key = id.report_key(rig.op(&id).round);
        let question = Question { request: "alpha", text: "Pick a branch", kind: AskKind::Question, until: None };
        let permission = Question { request: "beta", text: "", kind: AskKind::Access, until: None };
        let doors = rig.dispatcher("before");
        let first = doors.observe_cards(&id, &key, &here, &[question]).unwrap()[0];
        let second = doors.observe_cards(&id, &key, &here, &[permission, question]).unwrap()[0];
        let restart = rig.dispatcher("after");
        assert_eq!(restart.observe_cards(&id, &key, &here, &[question, permission]), Ok(vec![]));
        assert_eq!(rig.op(&id).live_ask(question.request).unwrap().seq, first);
        assert_eq!(rig.op(&id).live_ask(permission.request).unwrap().seq, second);
        let (other, _) = rig.running("sibling");
        assert!(restart.observe_cards(&other, &other.report_key(rig.op(&other).round), &here, &[]).is_err());
        assert_eq!(restart.observe_cards(&id, &key, &here, &[question]), Ok(vec![]));
        assert_eq!(rig.op(&id).phase, Phase::NeedsAnswer);
        assert!(rig.op(&id).live_ask(permission.request).is_none());
        assert_eq!(rig.op(&id).live_ask(question.request).unwrap().seq, first);
        restart.observe_cards(&id, &key, &here, &[]).unwrap();
        assert_eq!(rig.op(&id).phase, Phase::Running);
    }

    #[test]
    fn a_replayed_request_cannot_take_an_old_answer_or_cross_to_another_parent() {
        use super::super::answer::{Answered, Reply};
        let rig = Rig::new("replaced-answer");
        let (id, native) = rig.running("active");
        let here = child(&native);
        let key = id.report_key(rig.op(&id).round);
        let first = Question { request: "palette", text: "Select a channel", kind: AskKind::Question, until: None };
        let old = rig.dispatcher("previous").observe_cards(&id, &key, &here, &[first]).unwrap()[0];
        let next = rig.dispatcher("restored");
        let access = Question { kind: AskKind::Access, ..first };
        let seq = next.observe_cards(&id, &key, &here, &[access]).unwrap()[0];
        let stale = Reply { id: &id, by: Actor::Person, request: first.request, seq: old, text: "violet" };
        assert!(next.answer(&stale, &rig.here()).is_err());
        assert!(next.answer(&Reply { seq, ..stale }, &rig.here()).is_err());
        assert!(rig.agents.answers().is_empty());
        next.observe_cards(&id, &key, &here, &[]).unwrap();
        let fresh = next.observe_cards(&id, &key, &here, &[first]).unwrap()[0];
        assert!(next.answer(&stale, &rig.here()).is_err());
        let caller = rig.op(&id).caller;
        let foreign = Caller { thread: format!("{}-next", caller.thread), ..caller.clone() };
        rig.agents.hold(&native, first.request);
        let answer = Reply { seq: fresh, by: Actor::Parent(&caller), ..stale };
        assert!(next.answer(&Reply { by: Actor::Parent(&foreign), ..answer }, &rig.here()).is_err());
        assert!(rig.agents.answers().is_empty());
        assert_eq!(next.answer(&answer, &rig.here()), Ok(Answered::Sent));
        assert_eq!(next.answer(&answer, &rig.here()), Ok(Answered::Already));
        assert_eq!(rig.agents.answers().len(), 1);
        assert_eq!(rig.op(&id).phase, Phase::Running);
    }

    #[test]
    fn reattach_then_replace_and_cancel_the_same_request() {
        let rig = Rig::new("card-reattach");
        let (id, native) = rig.running("observe");
        let here = child(&native);
        let round = rig.op(&id).round;
        let key = id.report_key(round);
        let card = Question { request: "53", text: "Choose an output", kind: AskKind::Question, until: None };
        let first = rig.dispatcher("first");
        let seq = first.observe_cards(&id, &key, &here, &[card]).unwrap()[0];
        let next = rig.dispatcher("next");
        assert_eq!(next.observe_cards(&id, &key, &here, &[card]), Ok(vec![]));
        let access = Question { kind: AskKind::Access, ..card };
        let replaced = next.observe_cards(&id, &key, &here, &[access]).unwrap()[0];
        assert_ne!(seq, replaced);
        let caller = rig.op(&id).caller;
        assert!(rig.book().questions_for(&caller).is_empty());
        assert_eq!(rig.book().approvals_for(&caller).len(), 1);
        let binding = crate::assistants::id::BindingId::fresh(|id| Some(id) == caller.binding.as_ref()).unwrap();
        let rebound = Caller { binding: Some(binding), ..caller.clone() };
        assert_ne!(caller.binding, rebound.binding);
        assert!(rig.book().approvals_for(&rebound).is_empty());
        let foreign = Caller { agent: format!("{}-other", caller.agent), ..caller };
        assert!(rig.book().approvals_for(&foreign).is_empty());
        let elsewhere = super::super::record::Link { host: "elsewhere".into(), ..here.clone() };
        assert!(next.observe_cards(&id, &key, &elsewhere, &[]).is_err());
        assert_eq!(next.observe_cards(&id, &id.report_key(round + 1), &here, &[]), Ok(vec![]));
        assert!(rig.op(&id).live_ask(card.request).is_some());
        next.observe_cards(&id, &key, &here, &[]).unwrap();
        assert!(rig.op(&id).live_ask(card.request).is_none());
        assert_eq!(rig.op(&id).phase, Phase::Running);
        assert_eq!(next.observe_cards(&id, &key, &here, &[card]).unwrap().len(), 1);
    }
}
