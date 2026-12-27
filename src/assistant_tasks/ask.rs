//! The questions that the Thread of a task asks, and the answers to them, as changes to a `Book`.
//!
//! A question is kept with the task whose Thread asked it, under the exact id the agent gave the request and a number of its own (agents number their requests from the start in every Thread,
//! so an id is only ever read together with a task, and an id that is used again after it was closed is a NEWER question). It belongs to the conversation that handed the task out
//! (`Operation::caller`), and `questions_for` is how that conversation, and no other, is shown it.
//!
//! An answer follows the order of a start: it is marked before it is sent (`claim_answer`), and what it came to is written after (`answered`, `answer_refused`, `answer_unproven`). Every way a
//! reply can be late is refused here, on the question as it is NOW: one that was answered, ran out of time, was taken back, or is for an older question of the same id. A request for access is
//! never claimed for an answer at all: a person approves it in the Thread that asked.

use super::Fault;
use super::book::Book;
use super::id::OperationId;
use super::phase::Phase;
use super::record::{AskKind, AskState, Asked, Caller, Operation};

/// The most questions that are kept with a task. A new one lets go of the oldest that is closed; where all are waiting for an answer, it is not written.
pub const MOST_ASKS: usize = 8;
/// The most bytes of a question that are kept: the rest is cut. An agent's words are never refused for being long.
pub const MOST_QUESTION: usize = 1_200;
/// The most bytes of an answer.
#[cfg(any(test, not(feature = "gui")))]
pub const MOST_ANSWER: usize = 4_000;

/// A question as the Thread of a task asked it.
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    /// The id the agent gave the request.
    pub request: &'a str,
    pub text: &'a str,
    pub kind: AskKind,
    /// When the Thread stops waiting for it, in seconds since 1970, where it says.
    pub until: Option<u64>,
}

impl Question<'_> {
    /// Reconciliation and a press on a live card must agree on which
    /// request was recorded, including changes from text to access.
    pub(crate) fn matches(&self, saved: &Asked) -> bool {
        self.request == saved.request && self.kind == saved.kind
            && self.until == saved.until && clean(self.text) == saved.text
    }
}

/// What writing a question down came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raise {
    /// A new question, with this number among the task's.
    New { seq: u32 },
    /// The Thread still waits for a question with this id (a duplicate event): nothing was added.
    Again { seq: u32 },
}

/// What a claim for an answer came to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(any(test, not(feature = "gui")))]
pub enum AnswerClaim {
    /// Give it, with this key.
    Send { key: String },
    /// The question has this very answer already: nothing more is sent.
    Already,
}

/// Where a question is to be shown: the conversation that owns it and the exact ids an answer has to carry back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// The conversation that handed the task out.
    pub conversation: Caller,
    pub task: OperationId,
    pub title: String,
    pub request: String,
    pub seq: u32,
    pub kind: AskKind,
    pub text: String,
    pub until: Option<u64>,
}

/// What an agent said, made safe to keep: control characters other than line breaks and tabs are spaces, and the ends are trimmed.
pub(super) fn plain(text: &str) -> String {
    let plain: String = text.chars().map(|one| if one.is_control() && !matches!(one, '\n' | '\t') { ' ' } else { one }).collect();
    plain.trim().to_string()
}

/// A question as it is kept: plain, and no more than `MOST_QUESTION` bytes.
pub(super) fn clean(text: &str) -> String {
    crate::graphemes::head_bytes(&plain(text), MOST_QUESTION).to_string()
}

/// The words of an answer as they may be given: something to say, no longer than `MOST_ANSWER`, and no control characters but line breaks and tabs.
#[cfg(any(test, not(feature = "gui")))]
pub(super) fn answer_ok(text: &str) -> Result<(), Fault> {
    if text.trim().is_empty() {
        return Err(Fault::Text("the answer is empty".to_string()));
    }
    if text.len() > MOST_ANSWER {
        return Err(Fault::Text(format!("the answer is longer than {MOST_ANSWER} bytes")));
    }
    if text.chars().any(|one| one.is_control() && !matches!(one, '\n' | '\r' | '\t')) {
        return Err(Fault::Text("the answer has control characters in it".to_string()));
    }
    Ok(())
}

impl Book {
    /// A native id can recur across providers. Even an exact provider match
    /// is ambiguous if two operations claim the same conversation.
    pub(super) fn owns_card(&self, id: &OperationId, from: &super::record::Link) -> bool {
        let mut claims = self.operations.iter().filter(|op| op.host == from.host && op.executor.agent == from.agent
            && op.child.as_ref().is_some_and(|child| child.native == from.thread));
        claims.next().is_some_and(|op| &op.id == id) && claims.next().is_none()
    }

    /// Only open requests belong to the card mirror. A send in doubt
    /// requires separate proof even if its card disappears during replay.
    pub(super) fn sync_cards(&mut self, id: &OperationId, cards: &[Question<'_>], now: u64) -> Result<Vec<u32>, Fault> {
        let at = self.slot(id)?;
        let task = &self.operations[at];
        let stale: Vec<_> = task.asks.iter()
            .filter(|ask| ask.state == AskState::Open)
            .filter(|ask| !cards.iter().any(|next| next.matches(ask)))
            .map(|ask| ask.request.clone())
            .collect();
        for request in stale {
            self.close_ask(id, &request, now)?;
        }
        self.expire_asks(id, now)?;
        let mut fresh = Vec::new();
        for card in cards {
            if card.until.is_some_and(|until| until <= now) {
                continue;
            }
            if let Raise::New { seq } = self.raise(id, card, now)? {
                fresh.push(seq);
            }
        }
        Ok(fresh)
    }

    /// The questions that wait for an answer in the conversation `who`: those of the tasks that this very Thread handed out, and of no other Thread's.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn questions_for(&self, who: &Caller) -> Vec<Route> {
        self.waiting_for(who, AskKind::Question)
    }

    /// The requests for access that wait for a person in the Threads of the tasks that `who` handed out: where to send the person, never something to answer through the tasks.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn approvals_for(&self, who: &Caller) -> Vec<Route> {
        self.waiting_for(who, AskKind::Access)
    }

    #[cfg(any(test, not(feature = "gui")))]
    fn waiting_for(&self, who: &Caller, kind: AskKind) -> Vec<Route> {
        let mine = |caller: &Caller| caller == who;
        self.operations
            .iter()
            .filter(|one| mine(&one.caller))
            .flat_map(|one| one.asks.iter().filter(move |ask| ask.state == AskState::Open && ask.kind == kind).map(|ask| route(one, ask)))
            .collect()
    }

    /// The route of the question numbered `seq` of the task `id`.
    pub fn route_of(&self, id: &OperationId, seq: u32) -> Option<Route> {
        let one = self.get(id)?;
        one.asks.iter().find(|ask| ask.seq == seq).map(|ask| route(one, ask))
    }

    /// The Thread of the task `id` asked a question. A task that runs or already waits for an answer takes it; a task that does not (it was stopped, is gone, or is over) is told it is late. A
    /// question whose id is still waiting is the same question.
    pub(super) fn raise(&mut self, id: &OperationId, ask: &Question<'_>, now: u64) -> Result<Raise, Fault> {
        let at = self.slot(id)?;
        let request = ask.request;
        if super::line(request, "request id", false)? != request {
            return Err(Fault::Text("the request id of a question has to be one plain line".to_string()));
        }
        let one = &self.operations[at];
        if one.child.is_none() || one.stopping.is_some() || !matches!(one.phase, Phase::Running | Phase::NeedsAnswer) {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "asked a question of" });
        }
        if let Some(live) = one.live_ask(request) {
            // A replay cannot inherit the text route of an approval, or
            // substitute another question while an earlier send is in doubt.
            if !ask.matches(live) {
                return Err(Fault::NoQuestion);
            }
            return Ok(Raise::Again { seq: live.seq });
        }
        let seq = one.asks.iter().map(|have| have.seq).max().unwrap_or(0)
            .checked_add(1).ok_or(Fault::Choice("no answer keys remain for this task"))?;
        let room = one.asks.iter().position(|have| !have.is_live());
        if one.asks.len() >= MOST_ASKS && room.is_none() {
            return Err(Fault::Full { what: "questions of a task that wait for an answer", most: MOST_ASKS });
        }
        if one.phase == Phase::Running {
            self.go(at, Phase::NeedsAnswer, "asked a question of", now)?;
        }
        let one = self.op_mut(at);
        if one.asks.len() >= MOST_ASKS
            && let Some(old) = room
        {
            one.asks.remove(old);
        }
        one.asks.push(Asked { request: request.to_string(), seq, text: clean(ask.text), at: now, until: ask.until, state: AskState::Open, kind: ask.kind });
        one.changed = now;
        Ok(Raise::New { seq })
    }

    /// The position of the question numbered `seq` with this request id in the task at `at`.
    fn ask_slot(&self, at: usize, request: &str, seq: u32) -> Result<usize, Fault> {
        self.operations[at].asks.iter().position(|have| have.request == request && have.seq == seq).ok_or(Fault::NoQuestion)
    }

    /// When nothing is waited for any more, a task that waited for an answer goes on.
    fn resume(&mut self, at: usize, now: u64) -> Result<(), Fault> {
        let one = &self.operations[at];
        if one.phase == Phase::NeedsAnswer && !one.asks.iter().any(Asked::is_live) {
            let one = self.go(at, Phase::Running, "answered", now)?;
            one.note = None;
        }
        Ok(())
    }

    /// Marks an answer to the question `request` of the task `id` before it is given. It has to be for the newest question with that id (`seq`), which has to be a question and not a request
    /// for access, still open and in time, of a task that waits for it. The same answer again is answered, one that is being sent or whose fate cannot be told is refused, and another
    /// answer to a question that has one is refused.
    #[allow(clippy::too_many_arguments)]
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn claim_answer(&mut self, id: &OperationId, run: &str, by: &str, request: &str, seq: u32, digest: &str, now: u64) -> Result<AnswerClaim, Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.child.is_none() {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "answered" });
        }
        let ask = one.ask_named(request).ok_or(Fault::NoQuestion)?;
        if ask.seq != seq {
            return Err(Fault::StaleQuestion);
        }
        if ask.kind == AskKind::Access {
            return Err(Fault::AccessAsk);
        }
        match &ask.state {
            AskState::Open => {}
            AskState::Answered { by: sender, digest: have, .. } if sender == by && have == digest => return Ok(AnswerClaim::Already),
            AskState::Answered { .. } => return Err(Fault::QuestionClosed("it was answered already")),
            AskState::Expired { .. } => return Err(Fault::QuestionClosed("it ran out of time")),
            AskState::Withdrawn { .. } => return Err(Fault::QuestionClosed("the Thread does not wait for it any more")),
            AskState::Sending { run: mark, .. } => return Err(Fault::Answering { here: mark == run }),
            AskState::Unproven { .. } => return Err(Fault::AnswerUnproven),
        }
        if ask.until.is_some_and(|until| until <= now) {
            return Err(Fault::QuestionClosed("it ran out of time"));
        }
        if one.phase != Phase::NeedsAnswer || one.stopping.is_some() {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "answered" });
        }
        let slot = self.ask_slot(at, request, seq)?;
        let one = self.op_mut(at);
        one.asks[slot].state = AskState::Sending { at: now, by: by.to_string(), run: run.to_string(), digest: digest.to_string() };
        one.changed = now;
        Ok(AnswerClaim::Send { key: id.answer_key(seq) })
    }

    /// After recovery a retry shares the request and sequence. A delayed
    /// callback from the old process must not complete or reopen the retry.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn check_answer_send(&self, id: &OperationId, request: &str, seq: u32, run: &str, digest: &str) -> Result<(), Fault> {
        let one = self.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        let live = one.live_ask(request).ok_or(Fault::NoQuestion)?;
        if live.seq == seq && matches!(&live.state, AskState::Sending { run: mark, digest: have, .. } if mark == run && have == digest) {
            Ok(())
        } else {
            Err(Fault::StaleQuestion)
        }
    }

    /// The Thread has the answer. The task goes on when nothing else is waited for. The same news again changes nothing.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn answered(&mut self, id: &OperationId, request: &str, seq: u32, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.ask_slot(at, request, seq)?;
        let (by, digest) = match &self.operations[at].asks[slot].state {
            AskState::Answered { .. } => return Ok(()),
            AskState::Sending { by, digest, .. } | AskState::Unproven { by, digest, .. } => (by.clone(), digest.clone()),
            _ => return Err(Fault::Choice("that question was not being answered")),
        };
        self.op_mut(at).asks[slot].state = AskState::Answered { at: now, by, digest };
        self.resume(at, now)
    }

    /// The door refused the answer, for certain: the question is open as it was, with a note of why.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn answer_refused(&mut self, id: &OperationId, request: &str, seq: u32, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.ask_slot(at, request, seq)?;
        match self.operations[at].asks[slot].state {
            AskState::Open => return Ok(()),
            AskState::Sending { .. } | AskState::Unproven { .. } => {}
            _ => return Err(Fault::Choice("that question was not being answered")),
        }
        let one = self.op_mut(at);
        one.asks[slot].state = AskState::Open;
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }

    /// The answer may have reached the Thread and it cannot be told: it is not sent again until a person says what became of it. The task still waits.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn answer_unproven(&mut self, id: &OperationId, request: &str, seq: u32, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.ask_slot(at, request, seq)?;
        let (by, digest) = match &self.operations[at].asks[slot].state {
            AskState::Unproven { .. } => return Ok(()),
            AskState::Sending { by, digest, .. } => (by.clone(), digest.clone()),
            _ => return Err(Fault::Choice("that question was not being answered")),
        };
        let one = self.op_mut(at);
        one.asks[slot].state = AskState::Unproven { at: now, by, why: super::one_line(why), digest };
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }

    /// A person says whether an answer whose fate could not be proven arrived. The same word again changes nothing; one that cannot be what became of it is refused.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn settle_answer(&mut self, id: &OperationId, run: &str, request: &str, seq: u32, arrived: bool, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.ask_slot(at, request, seq)?;
        let state = self.operations[at].asks[slot].state.clone();
        match (state, arrived) {
            (AskState::Sending { run: mark, .. }, _) if mark == run => Err(Fault::Answering { here: true }),
            (AskState::Sending { .. } | AskState::Unproven { .. } | AskState::Answered { .. }, true) => self.answered(id, request, seq, now),
            (AskState::Sending { .. } | AskState::Unproven { .. } | AskState::Open, false) => self.answer_refused(id, request, seq, "a person said it did not arrive", now),
            _ => Err(Fault::Choice("that is not a thing that can have become of that answer")),
        }
    }

    /// The answers that a run that is over was sending have no answer: they cannot be told now. Says how many.
    pub(super) fn answers_cut_short(&mut self, id: &OperationId, run: &str, now: u64) -> Result<usize, Fault> {
        let at = self.slot(id)?;
        let cut = |ask: &Asked| matches!(&ask.state, AskState::Sending { run: mark, .. } if mark != run);
        let count = self.operations[at].asks.iter().filter(|ask| cut(ask)).count();
        if count == 0 {
            return Ok(0);
        }
        let one = self.op_mut(at);
        for ask in one.asks.iter_mut().filter(|ask| cut(ask)) {
            if let AskState::Sending { at: sent, by, digest, .. } = ask.state.clone() {
                ask.state = AskState::Unproven { at: sent, by, why: "Cursio stopped while it was being sent".to_string(), digest };
            }
        }
        one.changed = now;
        Ok(count)
    }

    /// Closes the questions of the task `id` whose time has run out, and lets the task go on when nothing else is waited for. Says whether anything was closed.
    pub(super) fn expire_asks(&mut self, id: &OperationId, now: u64) -> Result<bool, Fault> {
        let at = self.slot(id)?;
        let due = |ask: &Asked| ask.state == AskState::Open && ask.until.is_some_and(|until| until <= now);
        if !self.operations[at].asks.iter().any(due) {
            return Ok(false);
        }
        let one = self.op_mut(at);
        for ask in one.asks.iter_mut().filter(|ask| due(ask)) {
            ask.state = AskState::Expired { at: now };
        }
        one.changed = now;
        self.resume(at, now)?;
        Ok(true)
    }

    /// The Thread does not wait for the question `request` of the task `id` any more (it took it back, or it was approved in the Thread itself): it is closed, and the task goes on when nothing
    /// else is waited for. A question that is closed already stays as it is.
    pub(super) fn close_ask(&mut self, id: &OperationId, request: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        let Some(ask) = one.ask_named(request) else { return Err(Fault::NoQuestion) };
        if !ask.is_live() {
            return Ok(());
        }
        let seq = ask.seq;
        let slot = self.ask_slot(at, request, seq)?;
        let one = self.op_mut(at);
        one.asks[slot].state = AskState::Withdrawn { at: now };
        one.changed = now;
        self.resume(at, now)
    }

    /// The Thread of the task at `at` is not working any more (stopped, gone, or the task is over): what it waited for is taken back, since nobody is there to be answered.
    pub(super) fn withdraw_asks(&mut self, at: usize, now: u64) {
        if !self.operations[at].asks.iter().any(Asked::is_live) {
            return;
        }
        let one = self.op_mut(at);
        for ask in one.asks.iter_mut().filter(|ask| ask.is_live()) {
            ask.state = AskState::Withdrawn { at: now };
        }
        one.changed = now;
    }
}

fn route(one: &Operation, ask: &Asked) -> Route {
    Route {
        conversation: one.caller.clone(),
        task: one.id.clone(),
        title: one.title.clone(),
        request: ask.request.clone(),
        seq: ask.seq,
        kind: ask.kind,
        text: ask.text.clone(),
        until: ask.until,
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn a_late_callback_cannot_finish_a_retried_answer_after_recovery() {
        let rig = crate::assistant_tasks::fakes::Rig::new("late-answer");
        let (id, native) = rig.running("launch");
        let card = rig.asking(&native, "branch", AskKind::Question);
        let mut book = rig.book();
        let before = crate::sha256::hex(b"north");
        let after = crate::sha256::hex(b"south");
        book.claim_answer(&id, "first", "person", &card.request, card.seq, &before, 11).unwrap();
        book.answers_cut_short(&id, "second", 12).unwrap();
        assert!(book.check_answer_send(&id, &card.request, card.seq, "first", &before).is_err());
        book.settle_answer(&id, "second", &card.request, card.seq, false, 13).unwrap();
        book.claim_answer(&id, "second", "person", &card.request, card.seq, &after, 14).unwrap();
        assert!(book.check_answer_send(&id, &card.request, card.seq, "first", &after).is_err());
        assert!(book.check_answer_send(&id, &card.request, card.seq, "second", &before).is_err());
        book.check_answer_send(&id, &card.request, card.seq, "second", &after).unwrap();
        book.answered(&id, &card.request, card.seq, 15).unwrap();
        assert_eq!(book.get(&id).unwrap().phase, Phase::Running);
    }
}
