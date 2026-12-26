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
#[cfg(any(test, not(feature = "gui")))]
use super::dispatch::Here;
use super::follow::StopClaim;
#[cfg(any(test, not(feature = "gui")))]
use super::follow::Claim;
use super::id::OperationId;
#[cfg(any(test, not(feature = "gui")))]
use super::phase::Phase;
use super::ports::{Failed, StopRequest};
#[cfg(any(test, not(feature = "gui")))]
use super::ports::{Found, FollowUpRequest};
use super::record::{Caller, Operation};
#[cfg(any(test, not(feature = "gui")))]
use super::record::FollowState;
use super::refusal::Refused;
#[cfg(any(test, not(feature = "gui")))]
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

/// A message for the Thread of a task.
#[derive(Clone, Copy, Debug)]
#[cfg(any(test, not(feature = "gui")))]
pub struct FollowUp<'a> {
    pub id: &'a OperationId,
    pub by: Actor<'a>,
    /// What one press, or one event, of the follow-up is known by: a second one that comes with the same key and the same message is the same follow-up.
    pub press: &'a str,
    pub text: &'a str,
}

/// What a follow-up came to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(any(test, not(feature = "gui")))]
pub enum Followed {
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
        let op = self.task(ask.id)?;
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
        if !matches!(op.phase, Phase::Running | Phase::Interrupted | Phase::Ended) {
            return Err(Fault::Phase { id: op.id.clone(), phase: op.phase, doing: "followed up" }.into());
        }
        self.gate(&op, here)?;
        crate::assistant_availability::check(op.owner.as_str()).map_err(Refused::NotStarted)?;
        match self.finder.find(&self.lookup(&op, None, Some(&child.native))) {
            Found::Live { native } | Found::Resting { native, .. } if native == child.native => {}
            Found::Gone => return Err(Refused::NoThread),
            _ => return Err(Refused::Unasked),
        }
        if let Some(place) = &op.place
            && !super::dispatch::in_scope(&op, Path::new(&place.cwd), false)
        {
            return Err(Refused::Isolation(format!("the Worktree {} that was made for this task is not there any more", place.name)));
        }
        let sending = match self.tasks.change(|book, now| {
            let current = book.get(ask.id).ok_or_else(|| Fault::Unknown(ask.id.clone()))?;
            if current.child != op.child || current.round != op.round || current.phase != op.phase || current.stops != op.stops {
                return Err(Fault::Phase { id: op.id.clone(), phase: current.phase, doing: "followed up" });
            }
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
                Err(Failed::Nothing(why)) => book.follow_refused(ask.id, ask.press, why, now),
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
