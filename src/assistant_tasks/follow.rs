//! What is done to a task after it has started, as changes to a `Book`: messages sent to its Thread, and stopping its work.
//!
//! The order is the one of a start. A message is marked before it is sent, in the same write that checks everything about the task (`claim_follow`); what it came to is written after
//! (`follow_sent`, `follow_refused` or `follow_unproven`). A message that cannot be proven is not sent again for the same press: a person says what became of it. A stop is marked the same way
//! (`claim_stop`), and what it came to is `stopped`, `stop_refused` or `stop_unproven`. None of these touches another task, the Worktree of the task or what its Thread has written.

use super::Fault;
use super::book::Book;
use super::id::OperationId;
use super::life::Claimed;
use super::phase::{Phase, Reason};
#[cfg(any(test, not(feature = "gui")))]
use super::phase::Outcome;
#[cfg(any(test, not(feature = "gui")))]
use super::propose::packet_ok;
use super::record::{FollowState, Start};
#[cfg(any(test, not(feature = "gui")))]
use super::record::{Delivery, Follow};

/// The most follow-ups that are kept with a task. A new one lets go of the oldest that is settled.
#[cfg(any(test, not(feature = "gui")))]
pub const MOST_FOLLOWS: usize = 8;

/// A message that is to be sent: its number among the task's, and its key at the door.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(any(test, not(feature = "gui")))]
pub struct Sending {
    pub seq: u32,
    pub key: String,
}

/// What a claim for a message came to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(any(test, not(feature = "gui")))]
pub enum Claim {
    /// Send it, with this key.
    Send(Sending),
    /// This press sent this very message already: nothing more is sent.
    Sent { seq: u32 },
}

/// What a claim for a stop came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopClaim {
    /// Send the stop, with this key.
    Send(Claimed),
    /// The task is stopped already.
    Already,
}

impl Book {
    /// Marks a message for the Thread of the task `id`, known by `press`, before it is sent. The task has to have a Thread and to be running, interrupted, or over with its result delivered (a task
    /// that is over is taken up again when the message is sent). The same press with the same message is the same follow-up: one that was sent is answered, one that is being sent or whose
    /// fate cannot be told is refused, and one that the door refused for certain may be tried again, with a key of its own.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn claim_follow(&mut self, id: &OperationId, run: &str, press: &str, text: &str, now: u64) -> Result<Claim, Fault> {
        let at = self.slot(id)?;
        let canonical = super::line(press, "press key", false)?;
        // A receipt must identify exactly the press that reached the door.
        if canonical != press {
            return Err(Fault::Choice("the press key must be canonical"));
        }
        let press = canonical;
        packet_ok(text)?;
        let digest = crate::sha256::hex(text.as_bytes());
        let one = &self.operations[at];
        match one.phase {
            Phase::Running | Phase::Interrupted if one.child.is_some() => {}
            Phase::Ended if one.child.is_some() && matches!(one.outcome, Some(Outcome::Done | Outcome::Blocked | Outcome::Failed | Outcome::Stopped)) => {
                if one.owes_delivery() {
                    return Err(Fault::Owed(id.clone()));
                }
            }
            phase => return Err(Fault::Phase { id: id.clone(), phase, doing: "followed up" }),
        }
        let known = one.follows.iter().position(|have| have.press == press);
        if let Some(slot) = known {
            let have = &one.follows[slot];
            if have.digest != digest {
                return Err(Fault::PressReused(id.clone()));
            }
            match &have.state {
                FollowState::Sent { .. } => return Ok(Claim::Sent { seq: have.seq }),
                FollowState::Claimed => return Err(Fault::Following { here: have.run == run }),
                FollowState::Unproven { .. } => return Err(Fault::FollowUnproven),
                FollowState::Refused { .. } => {}
            }
        }
        self.checked_worker(one)?;
        // A saved result is a link to this worker, not authority to write
        // to whichever session a changed child happens to name.
        if one.report.is_some() && super::deliver::worker_report(one).is_none() {
            return Err(Fault::Choice("the result belongs to a different worker"));
        }
        // A restored card may still be awaiting proof after the worker stops.
        // Only the answer route can resolve it, including an access request.
        if one.asks.iter().any(|ask| ask.is_live()) {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "followed up" });
        }
        if one.stopping.is_some() {
            return Err(Fault::StopBusy);
        }
        if let Some(busy) = one.follows.iter().find(|have| have.state == FollowState::Claimed) {
            return Err(Fault::Following { here: busy.run == run });
        }
        let seq = one.follows.iter().map(|have| have.seq).max().unwrap_or(0)
            .checked_add(1).ok_or(Fault::Choice("no follow-up keys remain for this task"))?;
        if one.phase == Phase::Ended && one.round == u32::MAX {
            return Err(Fault::Choice("no follow-up keys remain for this task"));
        }
        let key = id.follow_key(seq);
        // Retrying a refusal replaces its slot, so vector order is not attempt order.
        let room = one.follows.iter().enumerate()
            .filter(|(_, have)| matches!(have.state, FollowState::Sent { .. } | FollowState::Refused { .. }))
            .min_by_key(|(_, have)| have.seq)
            .map(|(slot, _)| slot);
        if known.is_none() && one.follows.len() >= MOST_FOLLOWS && room.is_none() {
            return Err(Fault::Full { what: "follow-ups of a task", most: MOST_FOLLOWS });
        }
        // Only a message claimed after the previous turn settled may reopen it.
        // Timestamps can tie or move backwards across a restart.
        let resume_round = matches!(one.phase, Phase::Interrupted | Phase::Ended).then_some(one.round);
        if let Some(slot) = known && one.follows[slot].resume_round != resume_round {
            return Err(Fault::Choice("this reply belongs to an earlier turn"));
        }
        let entry = Follow {
            resume_round, press, digest, seq, key: key.clone(), run: run.to_string(), at: now,
            text: Some(text.to_string()), state: FollowState::Claimed,
        };
        let one = self.op_mut(at);
        match known {
            Some(slot) => one.follows[slot] = entry,
            None => {
                if one.follows.len() >= MOST_FOLLOWS
                    && let Some(old) = room
                {
                    one.follows.remove(old);
                }
                one.follows.push(entry);
            }
        }
        one.changed = now;
        Ok(Claim::Send(Sending { seq, key }))
    }

    /// The index of the follow-up known by `press` in the task at `at`.
    #[cfg(any(test, not(feature = "gui")))]
    fn follow_slot(&self, at: usize, press: &str) -> Result<usize, Fault> {
        self.operations[at].follows.iter().position(|have| have.press == press).ok_or(Fault::Choice("no message was sent with that press"))
    }

    /// The Thread has the message. A task that was interrupted or over runs again. The same news again changes nothing.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn follow_sent(&mut self, id: &OperationId, press: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.follow_slot(at, press)?;
        let one = &self.operations[at];
        match &one.follows[slot].state {
            FollowState::Sent { .. } => return Ok(()),
            FollowState::Claimed | FollowState::Unproven { .. } => {}
            FollowState::Refused { .. } => return Err(Fault::Choice("that message was refused at the door: nothing was sent")),
        }
        let phase = one.phase;
        // A stop or result may have won while the message was in flight. Record
        // its acknowledgement without reopening that task or losing its report.
        let resume = one.follows[slot].resume_round == Some(one.round)
            && (phase == Phase::Interrupted || (phase == Phase::Ended && !one.owes_delivery() && one.report.is_some()));
        if resume && phase == Phase::Ended && one.round == u32::MAX {
            return Err(Fault::Choice("no follow-up keys remain for this task"));
        }
        if resume {
            self.go(at, Phase::Running, "followed up", now)?;
        }
        let one = self.op_mut(at);
        if resume {
            one.reason = None;
            one.note = None;
        }
        if resume && phase == Phase::Ended {
            one.round += 1;
            one.outcome = None;
            one.report = None;
            if one.place.is_none() {
                one.tree = None;
            }
            one.delivery = Delivery::Owed;
        }
        let follow = &mut one.follows[slot];
        follow.state = FollowState::Sent { at: now };
        follow.text = None;
        one.changed = now;
        Ok(())
    }

    /// The door refused the message, for certain: nothing was sent, and the same press may try again.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn follow_refused(&mut self, id: &OperationId, press: &str, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.follow_slot(at, press)?;
        match self.operations[at].follows[slot].state {
            FollowState::Refused { .. } => return Ok(()),
            FollowState::Claimed | FollowState::Unproven { .. } => {}
            FollowState::Sent { .. } => return Err(Fault::Choice("that message was sent already")),
        }
        let one = self.op_mut(at);
        let follow = &mut one.follows[slot];
        follow.state = FollowState::Refused { why: super::one_line(why) };
        follow.text = None;
        one.changed = now;
        Ok(())
    }

    /// The message may have been sent and it cannot be told: it is not sent again for this press until a person says what became of it. The task stays where it is.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn follow_unproven(&mut self, id: &OperationId, press: &str, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.follow_slot(at, press)?;
        match self.operations[at].follows[slot].state {
            FollowState::Unproven { .. } => return Ok(()),
            FollowState::Claimed => {}
            FollowState::Sent { .. } | FollowState::Refused { .. } => return Err(Fault::Choice("what became of that message is known")),
        }
        let one = self.op_mut(at);
        let follow = &mut one.follows[slot];
        follow.state = FollowState::Unproven { why: super::one_line(why) };
        follow.text = None;
        one.changed = now;
        Ok(())
    }

    /// A person says whether a message whose fate could not be proven arrived. The same word again changes nothing; one that is not a thing that can have become of the message is refused.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn settle_follow(&mut self, id: &OperationId, run: &str, press: &str, sent: bool, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let slot = self.follow_slot(at, press)?;
        let (state, mine) = {
            let have = &self.operations[at].follows[slot];
            (have.state.clone(), have.run == run)
        };
        match (state, sent) {
            (FollowState::Claimed, _) if mine => Err(Fault::Following { here: true }),
            (FollowState::Claimed | FollowState::Unproven { .. } | FollowState::Sent { .. }, true) => self.follow_sent(id, press, now),
            (FollowState::Claimed | FollowState::Unproven { .. } | FollowState::Refused { .. }, false) => self.follow_refused(id, press, "a person said it did not arrive", now),
            _ => Err(Fault::Choice("that is not a thing that can have become of that message")),
        }
    }

    /// The messages that a run that is over was sending have no answer: they cannot be told now. Says how many.
    pub(super) fn follows_cut_short(&mut self, id: &OperationId, run: &str, now: u64) -> Result<usize, Fault> {
        let at = self.slot(id)?;
        let cut = self.operations[at].follows.iter().filter(|have| have.state == FollowState::Claimed && have.run != run).count();
        if cut == 0 {
            return Ok(0);
        }
        let one = self.op_mut(at);
        for follow in one.follows.iter_mut().filter(|have| have.state == FollowState::Claimed && have.run != run) {
            follow.state = FollowState::Unproven { why: "Cursio stopped while it was being sent".to_string() };
            follow.text = None;
        }
        one.changed = now;
        Ok(cut)
    }

    /// Marks a stop of the Thread of the task `id` before it is sent. The task has to be running or waiting for an answer, or be one whose stop could not be proven (a person asking again is the
    /// way to try again: a stop that is sent twice is harmless). A task that is stopped already is answered so. A stop that this run is making now is refused; one that a run that is over was
    /// making is taken over, and one that this run made and could not prove is tried again.
    pub(super) fn claim_stop(&mut self, id: &OperationId, run: &str, now: u64) -> Result<StopClaim, Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.child.is_none() {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "stopped" });
        }
        match (one.phase, one.reason) {
            (Phase::Interrupted, Some(Reason::Stopped)) => return Ok(StopClaim::Already),
            (Phase::Running | Phase::NeedsAnswer, _) | (Phase::Uncertain, Some(Reason::StopUnproven)) => {}
            (phase, _) => return Err(Fault::Phase { id: id.clone(), phase, doing: "stopped" }),
        }
        if one.phase != Phase::Uncertain && one.stopping.as_ref().is_some_and(|mark| mark.run == run) {
            return Err(Fault::StopBusy);
        }
        self.checked_worker(one)?;
        let attempt = one.stops.checked_add(1).ok_or(Fault::Choice("no stop keys remain for this task"))?;
        let key = id.stop_key(attempt);
        let one = self.op_mut(at);
        one.stops = attempt;
        one.stopping = Some(Start { attempt, key: key.clone(), run: run.to_string(), at: now });
        one.changed = now;
        Ok(StopClaim::Send(Claimed { attempt, key }))
    }

    /// The Thread's work is stopped, proven: the task is interrupted, and what it did stays where it is. The same news again changes nothing.
    pub(super) fn stopped(&mut self, id: &OperationId, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        match (one.phase, one.reason) {
            (Phase::Interrupted, Some(Reason::Stopped)) if one.stopping.is_none() => return Ok(()),
            (Phase::Interrupted, Some(Reason::Stopped)) => {
                self.op_mut(at).stopping = None;
                return Ok(());
            }
            (Phase::Running | Phase::NeedsAnswer, _) | (Phase::Uncertain, Some(Reason::StopUnproven)) => {}
            (phase, _) => return Err(Fault::Phase { id: id.clone(), phase, doing: "marked as stopped" }),
        }
        let one = self.go(at, Phase::Interrupted, "marked as stopped", now)?;
        one.reason = Some(Reason::Stopped);
        one.stopping = None;
        one.note = None;
        self.withdraw_asks(at, now);
        Ok(())
    }

    /// The door refused the stop, for certain: the Thread is as it was, and the task stays where it is with a note of why.
    pub(super) fn stop_refused(&mut self, id: &OperationId, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        if self.operations[at].stopping.is_none() {
            return Err(Fault::NotClaimed(id.clone()));
        }
        let one = self.op_mut(at);
        one.stopping = None;
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }

    /// The stop may have been made and it cannot be told: the task is not sure, the mark stays, and a person says what became of it (or asks again).
    pub(super) fn stop_unproven(&mut self, id: &OperationId, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.stopping.is_none() {
            return Err(Fault::NotClaimed(id.clone()));
        }
        if one.phase != Phase::Uncertain {
            self.go(at, Phase::Uncertain, "marked as not sure", now)?;
        }
        let one = self.op_mut(at);
        one.reason = Some(Reason::StopUnproven);
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }
}

/// Identity captured when the message menu opens. A row number alone can
/// refer to different content after replay or a switch in the same pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowSource {
    pub owner: String,
    pub scope: String,
    pub profile: u64,
    pub binding: String,
    pub project: String,
    pub thread: String,
    pub item: usize,
    pub revision: String,
    pub report: Option<String>,
}

impl FollowSource {
    /// A replayed menu action may append to the current draft only while
    /// the item still belongs to this conversation.
    pub(crate) fn accepts(&self, current: &Self) -> bool {
        !self.owner.is_empty() && !self.thread.is_empty() && !self.scope.is_empty()
            && !self.project.is_empty() && !self.binding.is_empty() && !self.revision.is_empty() && self == current
    }
}

#[cfg(test)]
mod receipt_tests {
    use super::*;

    #[test]
    fn an_exhausted_stop_counter_cannot_issue_a_reused_receipt() {
        let rig = crate::assistant_tasks::fakes::Rig::new("stop-receipts");
        let (id, _) = rig.running("dispatch");
        let mut book = rig.book();
        let slot = book.slot(&id).unwrap();
        book.op_mut(slot).stops = u32::MAX;
        let before = book.get(&id).unwrap().clone();
        assert!(matches!(book.claim_stop(&id, "restored", 33), Err(Fault::Choice(_))));
        assert_eq!(book.get(&id), Some(&before));
    }
}
