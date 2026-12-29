//! The first half of a task's life, as changes to a `Book`: written down, said yes to, claimed for a start, and what the start came to.
//!
//! Each change is made to a copy that `Tasks::change` writes whole, or not at all. The order is what keeps a double press, a duplicate event and a restart in the middle of a start from making
//! a second Thread:
//!
//! 1. `propose` writes the task down before anything is started, and a second press with the same key finds the task that the first made.
//! 2. `claim` marks one try to start (`Operation::start`) in the same write that checks the caps, so that of two presses at one moment one gets the try and the other is told it is being made.
//! 3. The start itself is made outside the file. What it came to is written next: `started` (the Thread is there), `start_refused` (nothing was started, and the words say why) or `start_unproven`
//!    (it cannot be told, so nothing is sent again until a person says what became of it: `reconcile`).

use super::Fault;
use super::book::Book;
use super::id::OperationId;
use super::limits::Limits;
use super::phase::{Outcome, Phase, Reason};
use super::record::{Access, Basis, Caller, Child, Delivery, Executor, Operation, Origin, Packet, Place, Start};
use crate::assistants::id::{AssistantId, ProjectId};
use serde_json::Map;
use std::path::Path;

/// What a task is made of when it is written down: everything that a person is shown before they say yes.
#[derive(Clone, Debug)]
pub struct Draft {
    /// What one press, one event or one scheduled run is known by.
    pub press: String,
    pub origin: Origin,
    pub owner: AssistantId,
    pub caller: Caller,
    pub executor: Executor,
    pub host: String,
    pub account: String,
    pub project: ProjectId,
    pub folder: String,
    pub access: Access,
    pub title: String,
    /// The brief, exactly as it was previewed.
    pub packet: String,
}

/// The task that `propose` made or found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposed {
    pub id: OperationId,
    /// False where the press had made the task already: the same task is answered again and nothing is added.
    pub fresh: bool,
}

/// One try to start, as it was marked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claimed {
    pub attempt: u32,
    /// What this try is known by to whatever starts Threads (`OperationId::key`).
    pub key: String,
}

/// Whether two writings of a Worktree's folder are one working tree: the same words, and on Windows also the same place written in other letters, with the other slash, with a separator at its end or in
/// the long form that starts with `\\?\`. A Unix tells folders by their words alone.
fn same_tree(one: &str, other: &str) -> bool {
    one == other || (cfg!(windows) && crate::os_fs::same_place(Path::new(one), Path::new(other)))
}

impl Operation {
    // A stale receipt must never turn a completed round, a stop or a
    // pending approval into a fresh launch, even on a partially restored row.
    fn awaiting_first_thread(&self) -> bool {
        self.child.is_none() && self.stopping.is_none() && self.report.is_none() && self.outcome.is_none()
            && self.replaced_by.is_none() && !self.linked && self.round == 0 && self.stops == 0
            && self.asks.is_empty() && self.follows.is_empty()
    }

    pub fn has_start_claim(&self) -> bool {
        self.awaiting_first_thread() && self.start.as_ref().is_some_and(|mark| {
            self.attempt != 0 && mark.attempt == self.attempt && mark.key == self.id.key(self.attempt) && !mark.run.trim().is_empty()
        })
    }
}

impl Book {
    /// Writes the task `draft` down, in the place `Proposed`. A press that made a task already finds it again (a press that comes with another task under the same key is refused, and nothing is
    /// added); the caps of what may wait and how deep a task may be are looked at here, and a book that is full lets go of its oldest task that nothing more is owed for.
    pub(super) fn propose(&mut self, draft: Draft, limits: &Limits, now: u64) -> Result<Proposed, Fault> {
        self.propose_with_image(draft, limits, now, None)
    }

    pub(super) fn propose_with_image(&mut self, draft: Draft, limits: &Limits, now: u64,
        image: Option<&crate::assistant_grants::packet::Attachment>) -> Result<Proposed, Fault> {
        let Draft { press, origin, owner, caller, executor, host, account, project, folder, access, title, packet } = draft;
        let mut other = Map::new();
        if let Some(selected) = image {
            other.insert(super::record::IMAGE.into(), serde_json::to_value(selected).map_err(|_| Fault::Text(crate::assistant_grants::packet::REATTACH.into()))?);
        }
        let packet = Packet { digest: crate::assistant_grants::packet::brief_digest(&packet, image), bytes: packet.len() as u64, text: Some(packet) };
        let digest = Basis { owner: &owner, caller: &caller, executor: &executor, host: &host, account: &account, project: &project, folder: &folder, access, title: &title, packet: &packet.digest }
            .digest();
        if let Some(have) = self.by_press(&press) {
            return if have.digest == digest { Ok(Proposed { id: have.id.clone(), fresh: false }) } else { Err(Fault::PressReused(have.id.clone())) };
        }
        let depth = limits.depth_of(self, &caller).map_err(Fault::Limit)?;
        limits.room_to_hand_out(self, &caller, now).map_err(Fault::Limit)?;
        limits.room_to_propose(self, &owner).map_err(Fault::Limit)?;
        if self.operations.len() >= super::MOST_OPERATIONS {
            self.make_room()?;
        }
        let id = OperationId::fresh(|id| self.get(id).is_some()).ok_or(Fault::NoId)?;
        self.dirty = true;
        self.operations.push(Operation {
            id: id.clone(),
            press,
            origin,
            owner,
            caller,
            executor,
            host,
            account,
            project,
            folder,
            access,
            title,
            packet,
            digest,
            depth,
            phase: Phase::Proposed,
            outcome: None,
            reason: None,
            note: None,
            replaced_by: None,
            attempt: 0,
            start: None,
            grant: None,
            place: None,
            child: None,
            linked: false,
            asks: Vec::new(),
            report: None,
            tree: None,
            delivery: Delivery::Owed,
            follows: Vec::new(),
            round: 0,
            stops: 0,
            stopping: None,
            made: now,
            changed: now,
            other,
        });
        Ok(Proposed { id, fresh: true })
    }

    /// Lets go of the oldest task that is over and has nothing more owed for it, to make room for a new one.
    fn make_room(&mut self) -> Result<(), Fault> {
        let oldest = self.operations.iter().enumerate().filter(|(_, one)| one.is_settled() && !one.queued()).min_by_key(|(_, one)| one.changed).map(|(at, _)| at);
        let Some(at) = oldest else { return Err(Fault::Full { what: "tasks", most: super::MOST_OPERATIONS }) };
        self.operations.remove(at);
        self.dirty = true;
        Ok(())
    }

    /// Moves the task at `at` to `to`, if the table of moves has it (`Phase::can_go`); `doing` is what was being done, for the words of the refusal.
    pub(super) fn go(&mut self, at: usize, to: Phase, doing: &'static str, now: u64) -> Result<&mut Operation, Fault> {
        let (id, from) = (self.operations[at].id.clone(), self.operations[at].phase);
        if !from.can_go(to) {
            return Err(Fault::Phase { id, phase: from, doing });
        }
        let one = self.op_mut(at);
        // Once the task moves on, even a later interruption in the same round
        // belongs to different work than a pending message could resume.
        if matches!(from, Phase::Interrupted | Phase::Ended) {
            for follow in &mut one.follows {
                follow.resume_round = None;
            }
        }
        one.phase = to;
        one.changed = now;
        Ok(one)
    }

    /// Says yes to the task: the grant `grant` (by its id only) covers it, and it waits to be started. The same yes again changes nothing.
    pub(super) fn approve(&mut self, id: &OperationId, grant: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let grant = super::line(grant, "grant", false)?;
        let one = &self.operations[at];
        match one.phase {
            Phase::Proposed => {}
            Phase::Waiting if one.start.is_none() => {
                if one.grant.as_deref() != Some(grant.as_str()) {
                    let one = self.op_mut(at);
                    one.grant = Some(grant);
                    one.changed = now;
                }
                return Ok(());
            }
            phase => return Err(Fault::Phase { id: id.clone(), phase, doing: "said yes to" }),
        }
        let one = self.go(at, Phase::Waiting, "said yes to", now)?;
        one.grant = Some(grant);
        Ok(())
    }

    /// Record the new preview only for a withdrawn offer in the same conversation. A client following
    /// the first id still sees the withdrawal and must ask about the second id separately.
    pub fn link_preview(&mut self, old: &OperationId, fresh: &OperationId) -> Result<(), Fault> {
        let at = self.slot(old)?;
        let next = self.slot(fresh)?;
        let (first, second) = (&self.operations[at], &self.operations[next]);
        if at < next && first.phase == Phase::Ended && first.outcome == Some(Outcome::Withdrawn)
            && first.replaced_by.is_none() && first.owner == second.owner && first.caller == second.caller
            && first.project == second.project && first.host == second.host && first.account == second.account
        {
            self.op_mut(at).replaced_by = Some(fresh.clone());
        }
        Ok(())
    }

    /// Takes a task back that was not started: it ends as `Withdrawn`. One that was taken back already stays so.
    pub(super) fn withdraw(&mut self, id: &OperationId, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase == Phase::Ended && one.outcome == Some(Outcome::Withdrawn) {
            return Ok(());
        }
        if one.start.is_some() {
            return Err(Fault::Starting { here: false });
        }
        // The table of moves lets a task whose Thread was started end, and that is for a stop and for a result: such a task is never called "not started".
        if !matches!(one.phase, Phase::Proposed | Phase::Waiting) {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "taken back" });
        }
        let one = self.go(at, Phase::Ended, "taken back", now)?;
        one.outcome = Some(Outcome::Withdrawn);
        one.other.remove(super::record::IMAGE);
        one.packet.text = None;
        Ok(())
    }

    /// Marks one try to start for the task `id` and says its number and key. The task has to be waiting with no try marked; the caps of what runs are looked at in the same change; a try that
    /// is marked already is `Fault::Starting`, so that of two presses at one moment only one starts the Thread.
    #[cfg(test)]
    pub fn claim_for_guard_test(&mut self, id: &OperationId, run: &str, now: u64) -> Result<Claimed, Fault> {
        self.claim(id, run, &Limits::default(), now)
    }

    pub(super) fn claim(&mut self, id: &OperationId, run: &str, limits: &Limits, now: u64) -> Result<Claimed, Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase != Phase::Waiting {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "started" });
        }
        if let Some(start) = &one.start {
            return Err(Fault::Starting { here: start.run == run });
        }
        if !one.awaiting_first_thread() {
            return Err(Fault::NotClaimed(id.clone()));
        }
        limits.room_to_start(self, one).map_err(Fault::Limit)?;
        let one = self.op_mut(at);
        one.attempt += 1;
        let key = id.key(one.attempt);
        one.start = Some(Start { attempt: one.attempt, key: key.clone(), run: run.to_string(), at: now });
        one.note = None;
        one.changed = now;
        Ok(Claimed { attempt: one.attempt, key })
    }

    /// Writes down the Worktree that was made for the task whose try is marked, before anything is started in it. A Worktree that a task is working in (or is being started in, or may have been
    /// started in) is never written down for another task: two Threads do not share one working tree.
    pub(super) fn placed(&mut self, id: &OperationId, place: Place, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase != Phase::Waiting || one.start.is_none() {
            return Err(Fault::NotClaimed(id.clone()));
        }
        if one.place.as_ref() == Some(&place) {
            return Ok(());
        }
        let held = |other: &&Operation| other.id != one.id && other.host == one.host && other.is_active() && other.place.as_ref().is_some_and(|have| same_tree(&have.path, &place.path));
        if self.operations.iter().any(|other| held(&other)) {
            return Err(Fault::PlaceTaken);
        }
        let one = self.op_mut(at);
        one.place = Some(place);
        one.changed = now;
        Ok(())
    }

    /// The Thread is there: the task is running in the Thread `child`. A try that was marked, or one that was not sure and that a person says was this Thread (`reconcile`), ends here; the same
    /// news again changes nothing. The brief is let go of: it is in the Thread now.
    pub(super) fn started(&mut self, id: &OperationId, child: Child, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let native = super::line(&child.native, "Thread id", false)?;
        let one = &self.operations[at];
        if one.phase == Phase::Running && one.child.as_ref().is_some_and(|have| have.native == native) {
            return Ok(());
        }
        // A stop can also be uncertain. Only a start of this exact
        // attempt may introduce a child, even when the row came from disk.
        if matches!(one.phase, Phase::Waiting | Phase::Uncertain)
            && (!one.has_start_claim()
                || (one.phase == Phase::Uncertain && one.reason != Some(Reason::StartUnproven)))
        {
            return Err(Fault::NotClaimed(id.clone()));
        }
        if !matches!(one.phase, Phase::Waiting | Phase::Uncertain) {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "started" });
        }
        // A start makes a Thread of its own. One that the book knows already as a conversation that hands out work (the parent's, or any other above it) would close a circle.
        let known = |other: &Operation| other.caller.thread == native && other.caller.host == one.host && other.caller.agent == one.executor.agent;
        if native == one.caller.thread || self.operations.iter().any(known) {
            return Err(Fault::OwnThread);
        }
        let taken = self.operations.iter().any(|other| {
            other.id != one.id && other.host == one.host && other.executor.agent == one.executor.agent && other.child.as_ref().is_some_and(|have| have.native == native)
        });
        if taken {
            return Err(Fault::ChildTaken);
        }
        let image = one.image().map_err(|why| Fault::Text(why.into()))?;
        if image.is_some() && !one.packet_intact() {
            return Err(Fault::Text(crate::assistant_grants::packet::REATTACH.into()));
        }
        let one = self.go(at, Phase::Running, "started", now)?;
        if let Some(selected) = image {
            one.other.remove(super::record::IMAGE);
            one.other.insert("delivered_image_sha256".into(), selected.sha256.into());
        }
        one.child = Some(Child { native, started: child.started });
        one.start = None;
        one.reason = None;
        one.note = None;
        one.packet.text = None;
        Ok(())
    }

    /// The try that is marked started nothing, and `why` says why: the task goes on waiting, and may be tried again when a person asks.
    pub(super) fn start_refused(&mut self, id: &OperationId, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase != Phase::Waiting || one.start.is_none() {
            return Err(Fault::NotClaimed(id.clone()));
        }
        let one = self.op_mut(at);
        one.start = None;
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }

    /// The try that is marked may have started the Thread and cannot be proven to have: the task is not sure (`Phase::Uncertain`), the mark stays (the key is what a look for the Thread is made
    /// with), and nothing is sent again.
    pub(super) fn start_unproven(&mut self, id: &OperationId, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase != Phase::Waiting || one.start.is_none() {
            return Err(Fault::NotClaimed(id.clone()));
        }
        let one = self.go(at, Phase::Uncertain, "started", now)?;
        one.reason = Some(Reason::StartUnproven);
        one.note = Some(super::one_line(why));
        Ok(())
    }
}
