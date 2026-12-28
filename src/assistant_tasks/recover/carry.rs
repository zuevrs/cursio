//! An unsent instruction and an attempted send have different restart
//! semantics. Move between them under the same lock as the send claim.
use crate::assistant_tasks::{Fault, dispatch::Dispatcher, record::Operation};
use serde::{Deserialize, Serialize};

const LIMIT: usize = 8;
const FIELD: &str = "queued_carry_v1";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Carry {
    pub press: String,
    pub text: String,
    target: String,
}

fn target(task: &Operation) -> Option<String> {
    let identity = (&task.id, &task.digest, &task.caller, &task.child.as_ref()?, &task.attempt,
        &task.grant, &task.place, &task.tree, task.stops);
    Some(crate::sha256::hex(&serde_json::to_vec(&identity).ok()?))
}

impl Operation {
    pub(crate) fn queued(&self) -> bool {
        self.other.contains_key(FIELD)
    }

    pub(crate) fn carry(&self) -> Result<Vec<Carry>, Fault> {
        let Some(value) = self.other.get(FIELD) else { return Ok(Vec::new()) };
        let invalid = || Fault::Choice("the queued messages belong to a different worker");
        let queue: Vec<Carry> = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
        let expected = target(self).ok_or_else(invalid)?;
        if self.digest != self.basis().digest() || queue.is_empty() || queue.len() > LIMIT
            || queue.iter().enumerate().any(|(i, item)| item.target != expected
                || queue[..i].iter().any(|earlier| earlier.press == item.press)
                || super::super::propose::packet_ok(&item.text).is_err()) {
            return Err(invalid());
        }
        Ok(queue)
    }

    fn set_carry(&mut self, queue: &[Carry]) {
        if queue.is_empty() {
            self.other.remove(FIELD);
        } else {
            self.other.insert(FIELD.into(), serde_json::json!(queue));
        }
    }
}

impl Dispatcher<'_> {
    /// A temporarily unreadable registry gives no permission to send or erase.
    pub(in crate::assistant_tasks) fn invalidate_carry(&self, task: &Operation, account: Option<&str>) -> Result<bool, Fault> {
        if !task.queued() { return Ok(false) }
        let people = self.people.read();
        if !crate::assistants::opening::readable(&people) { return Ok(false) }
        if task.carry().is_ok() && account.is_none_or(|current| current == task.account)
            && people.get(&task.owner).is_some_and(|one| super::current_agents(task, one))
            && people.held_for(&task.owner, &task.project, &task.host, task.made).is_ok()
            && self.return_allowed(task) && task.replaced_by.is_none() {
            return Ok(false);
        }
        self.tasks.change(|book, now| {
            if book.get(&task.id) != Some(task) { return Ok(false) }
            let at = book.slot(&task.id)?;
            let current = book.op_mut(at);
            current.set_carry(&[]);
            current.changed = now;
            Ok(true)
        })
    }
}

mod send {
    use super::*;
    use crate::assistant_tasks::{dispatch::Here, phase::{Phase, Outcome}, record::{Access, Delivery, FollowState},
        refusal::Refused, steer::{Actor, FollowUp, Followed}, id::OperationId, book::Book};

    impl Dispatcher<'_> {
        pub fn queue_follow_up(&self, ask: &FollowUp<'_>, here: &Here<'_>) -> Result<Followed, Refused> {
            let task = self.task(ask.id)?;
            if !ask.by.may_steer(&task) || !self.return_allowed(&task) { return Err(Refused::ForeignThread) }
            self.gate(&task, here)?;
            crate::assistant_tasks::propose::packet_ok(ask.text)?;
            if crate::assistant_tasks::line(ask.press, "press key", false)? != ask.press {
                return Err(Fault::Choice("the press key must be canonical").into());
            }
            self.tasks.change(|book, now| {
                if book.get(ask.id) != Some(&task) { return Err(Fault::NotClaimed(ask.id.clone())) }
                book.checked_worker(&task)?;
                if task.stopping.is_some() || !matches!(task.phase, Phase::Running | Phase::NeedsAnswer | Phase::Ended) {
                    return Err(Fault::Phase { id: task.id.clone(), phase: task.phase, doing: "queued" });
                }
                if let Some(old) = task.follows.iter().find(|f| f.press == ask.press) {
                    if old.digest != crate::sha256::hex(ask.text.as_bytes()) { return Err(Fault::PressReused(task.id.clone())) }
                    return match old.state {
                        FollowState::Sent { .. } => Ok(Followed::Already { seq: old.seq }),
                        _ => Err(Fault::FollowUnproven),
                    };
                }
                let mut queue = task.carry()?;
                if let Some(old) = queue.iter().find(|item| item.press == ask.press) {
                    return if old.text == ask.text { Ok(Followed::Queued) } else { Err(Fault::PressReused(task.id.clone())) };
                }
                if task.follows.iter().any(|f| f.state == FollowState::Claimed) {
                    return Err(Fault::Following { here: true });
                }
                if queue.len() >= LIMIT { return Err(Fault::Full { what: "queued messages", most: LIMIT }) }
                queue.push(Carry { press: ask.press.into(), text: ask.text.into(), target: target(&task).ok_or(Fault::ChildTaken)? });
                let at = book.slot(ask.id)?;
                let current = book.op_mut(at);
                current.set_carry(&queue);
                current.changed = now;
                Ok(Followed::Queued)
            }).map_err(Into::into)
        }

        /// One delivered round releases at most one instruction. Only a
        /// person may continue a write-capable worker following a restart.
        pub fn wake_queued(&self, id: &OperationId, here: &Here<'_>, confirmed: bool) -> Result<Option<Followed>, Refused> {
            let task = self.task(id)?;
            if !task.queued() || self.invalidate_carry(&task, Some(here.account))? { return Ok(None) }
            if task.phase != Phase::Ended || !matches!(task.delivery, Delivery::Delivered { .. })
                || task.stopping.is_some() || task.asks.iter().any(|ask| ask.is_live())
                || task.follows.iter().any(|f| matches!(f.state, FollowState::Claimed | FollowState::Unproven { .. }))
                || !confirmed && (task.access != Access::Read || task.place.is_some() || task.outcome != Some(Outcome::Done)) {
                return Ok(None);
            }
            let queue = task.carry()?;
            let first = &queue[0];
            if !confirmed && task.follows.iter().any(|f| f.press == first.press) { return Ok(None) }
            let ask = FollowUp { id, by: Actor::Parent(&task.caller), press: &first.press, text: &first.text };
            self.send_follow(&ask, here, Some(&task)).map(Some)
        }
    }

    impl Book {
        /// A definite refusal preserves the original message at the front
        /// for a deliberate retry. An unknown send never comes back here.
        pub(in crate::assistant_tasks) fn keep_refused(&mut self, before: &Operation) -> Result<(), Fault> {
            let at = self.slot(&before.id)?;
            let task = &self.operations[at];
            if target(task) == target(before) && task.round == before.round && task.phase == before.phase {
                let queue = before.carry()?;
                if task.carry()? == queue[1..] {
                    self.op_mut(at).set_carry(&queue);
                }
            }
            Ok(())
        }

        pub(in crate::assistant_tasks) fn take_carry(&mut self, task: &Operation, ask: &FollowUp<'_>) -> Result<(), Fault> {
            let queue = task.carry()?;
            if !queue.first().is_some_and(|first| first.press == ask.press && first.text == ask.text) {
                return Err(Fault::NotClaimed(task.id.clone()));
            }
            let at = self.slot(&task.id)?;
            self.op_mut(at).set_carry(&queue[1..]);
            Ok(())
        }
    }
}
