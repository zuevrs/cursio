//! Questions that the Thread of a task asks, and answers that reach them: what is shown to whom, and what is refused.
//!
//! - A question comes from the Thread of a task (`asked`), named by the Thread and by the exact id the agent gave the request. It is written down and shown (`Route`) to the conversation that
//!   handed the task out, and to no other.
//! - An answer names the task, the exact request id and the number of the question (`Reply`). It is given to that request of that Thread through the door (`Starter::answer`), or it is refused: a
//!   question that was answered, ran out of time, was taken back or was asked again since is closed, and an answer from another Thread is not heard.
//! - A person, or the conversation that handed the task out, may answer a question. NOBODY answers a request for access here: it is approved by a person in the Thread that asked, on the
//!   approval path that Thread already has, so that nothing in the tasks ever stands in for that yes.

use super::Fault;
use super::ask::{Question, Raise, Route};
#[cfg(any(test, not(feature = "gui")))]
use super::ask::{AnswerClaim, answer_ok};
use super::dispatch::Dispatcher;
#[cfg(any(test, not(feature = "gui")))]
use super::dispatch::Here;
use super::id::OperationId;
#[cfg(any(test, not(feature = "gui")))]
use super::ports::{AnswerRequest, Failed};
use super::record::{AskState, Link};
#[cfg(any(test, not(feature = "gui")))]
use super::record::AskKind;
use super::refusal::Refused;
#[cfg(any(test, not(feature = "gui")))]
use super::steer::Actor;

/// An answer to a question of the Thread of a task.
#[cfg(any(test, not(feature = "gui")))]
#[derive(Clone, Copy, Debug)]
pub struct Reply<'a> {
    pub id: &'a OperationId,
    pub by: Actor<'a>,
    /// The id the agent gave the request, exactly as it was shown.
    pub request: &'a str,
    /// The number of the question, as it was shown: an agent that uses an id again makes a newer question, and an answer to the older one is late.
    pub seq: u32,
    pub text: &'a str,
}

/// What writing a question down came to, with where it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Raised {
    New(Route),
    /// The Thread still waits for a question with this id (a duplicate event): nothing was added.
    Again(Route),
}

/// What an answer came to.
#[cfg(any(test, not(feature = "gui")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answered {
    /// The Thread has it, now.
    Sent,
    /// The question had this very answer already (a double press): nothing was sent.
    Already,
}

impl Dispatcher<'_> {
    /// The id of the task whose own Thread `from` is.
    pub(super) fn task_of(&self, from: &Link) -> Result<OperationId, Refused> {
        self.tasks.read().child_of_thread(&from.host, &from.agent, &from.thread).map(|one| one.id.clone()).ok_or(Refused::NotATasksThread)
    }

    /// The Thread `from` of a task asked `ask`. It is written down before anything else is done, and the task waits for an answer. The route says which conversation it is shown in and the
    /// ids an answer has to carry back.
    pub fn asked(&self, from: &Link, ask: &Question<'_>) -> Result<Raised, Refused> {
        let id = self.task_of(from)?;
        let (route, fresh) = self.tasks.change(|book, now| {
            if !book.owns_card(&id, from) {
                return Err(Fault::NoQuestion);
            }
            // A cancellation can retire the row as soon as the lock is released.
            let (seq, fresh) = match book.raise(&id, ask, now)? {
                Raise::New { seq } => (seq, true),
                Raise::Again { seq } => (seq, false),
            };
            Ok((book.route_of(&id, seq).ok_or(Fault::NoQuestion)?, fresh))
        })?;
        Ok(if fresh { Raised::New(route) } else { Raised::Again(route) })
    }

    /// The Thread `from` of a task does not wait for the question `request` any more (it took the question back, or a request for access was approved in the Thread itself): it is closed, and
    /// the task goes on if nothing else is waited for.
    pub fn question_closed(&self, from: &Link, request: &str) -> Result<(), Refused> {
        let id = self.task_of(from)?;
        self.tasks.change(|book, now| {
            if !book.owns_card(&id, from) {
                return Err(Fault::NoQuestion);
            }
            book.close_ask(&id, request, now)
        })?;
        Ok(())
    }

    /// Gives `reply.text` to the request of the Thread that asked, once. Every rule of a start is asked again first (a grant that was taken back stops it too), except for a request for access,
    /// which is refused whatever else is true.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn answer(&self, reply: &Reply<'_>, here: &Here<'_>) -> Result<Answered, Refused> {
        let op = self.task(reply.id)?;
        if !reply.by.may_steer(&op) {
            return Err(Refused::ForeignThread);
        }
        answer_ok(reply.text)?;
        // A question whose time has run out is closed before it is looked at, so that a late answer finds it closed.
        self.tasks.change(|book, now| book.expire_asks(reply.id, now))?;
        let op = self.task(reply.id)?;
        if !reply.by.may_steer(&op) {
            return Err(Refused::ForeignThread);
        }
        let Some(child) = &op.child else { return Err(Fault::Phase { id: op.id.clone(), phase: op.phase, doing: "answered" }.into()) };
        if op.ask_named(reply.request).is_some_and(|ask| ask.kind == AskKind::Access) {
            return Err(Fault::AccessAsk.into());
        }
        if matches!(op.ask_named(reply.request).map(|ask| &ask.state), Some(AskState::Open)) {
            self.question_folder(&op, here)?;
        }
        let digest = crate::sha256::hex(reply.text.as_bytes());
        let by = match reply.by {
            Actor::Person => "person",
            Actor::Parent(_) => "assistant",
        };
        let key = match self.tasks.change(|book, now| {
            let current = book.get(reply.id).ok_or_else(|| Fault::Unknown(reply.id.clone()))?;
            // A refusal can reopen a request while the grant is being checked.
            // Never send from a snapshot that skipped the gate or lost its child.
            if !reply.by.may_steer(current) {
                return Err(Fault::Choice("the conversation that handed over this task changed"));
            }
            if current != &op && current.ask_named(reply.request).is_some_and(|ask| ask.state == AskState::Open) {
                return Err(Fault::StaleQuestion);
            }
            book.checked_worker(current)?;
            book.claim_answer(reply.id, self.run, by, reply.request, reply.seq, &digest, now)
        })? {
            AnswerClaim::Already => return Ok(Answered::Already),
            AnswerClaim::Send { key } => key,
        };
        let request = AnswerRequest { id: &op.id, key: &key, host: &op.host, account: &op.account, agent: &op.executor.agent, native: &child.native, request: reply.request, text: reply.text };
        let outcome = self.starter.answer(&request);
        self.tasks.change(|book, now| {
            book.check_answer_send(reply.id, reply.request, reply.seq, self.run, &digest)?;
            match &outcome {
                Ok(()) => book.answered(reply.id, reply.request, reply.seq, now),
                Err(Failed::Nothing(why)) => book.answer_refused(reply.id, reply.request, reply.seq, why, now),
                Err(Failed::Unknown(why)) => book.answer_unproven(reply.id, reply.request, reply.seq, why, now),
            }
        })?;
        match outcome {
            Ok(()) => Ok(Answered::Sent),
            Err(Failed::Nothing(why)) => Err(Refused::NotAnswered(super::one_line(&why))),
            Err(Failed::Unknown(why)) => Err(Refused::AnswerUnproven(super::one_line(&why))),
        }
    }

    /// A person says whether an answer whose fate could not be proven arrived: the question is then settled as said (answered, or open again).
    #[cfg(any(test, not(feature = "gui")))]
    pub fn settle_answer(&self, id: &OperationId, request: &str, seq: u32, arrived: bool) -> Result<(), Refused> {
        self.tasks.change(|book, now| book.settle_answer(id, self.run, request, seq, arrived, now))?;
        Ok(())
    }

    /// Closes the questions whose time has run out, and says which tasks had any. Asked from time to time by whoever shows questions, and once by `restore`.
    pub fn expire_questions(&self) -> Result<Vec<OperationId>, Fault> {
        let now = self.tasks.now();
        let due: Vec<OperationId> = self
            .tasks
            .read()
            .all()
            .iter()
            .filter(|one| one.asks.iter().any(|ask| ask.state == AskState::Open && ask.until.is_some_and(|until| until <= now)))
            .map(|one| one.id.clone())
            .collect();
        let mut closed = Vec::new();
        for id in due {
            if self.tasks.change(|book, now| book.expire_asks(&id, now))? {
                closed.push(id);
            }
        }
        Ok(closed)
    }
}
