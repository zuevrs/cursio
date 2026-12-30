//! The runtime owns one coordinator per Room Thread. Only a finished reply releases its mentions for dispatch.

use super::record::{Attachment, Delivery, HandoffError, Room, RoomId, RoomTurn, State, TurnReservation};
use super::transcript::{RoomEntry, Sender, TopicDivider, Transcript};
use crate::assistants::id::AssistantId;
use std::collections::HashSet;
use std::sync::Arc;
use super::threads::RoomThreadId;

#[derive(Debug, Eq, PartialEq)]
pub enum DeliveryError {
    Busy,
    Unavailable,
    Stale,
    Duplicate,
    Handoff(HandoffError),
}

pub const PARALLEL_LIMIT: usize = 4;

#[derive(Clone)]
struct Active {
    lease: TurnReservation,
    mentions: Vec<Delivery>,
    partial: String,
}

/// One short excerpt per speaker, in dispatch order even when replies race.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoomRecap {
    pub request_id: String,
    pub replies: Vec<(AssistantId, String)>,
    pub omitted: usize,
}

#[derive(Clone)]
pub struct RoomCoordinator {
    room: Arc<Room>,
    thread: RoomThreadId,
    generation: u64,
    active: Vec<Active>,
    turn: Option<RoomTurn>,
    completed: Vec<(TurnReservation, String)>,
    history: Transcript,
}

impl RoomCoordinator {
    pub fn new(mut room: Room) -> Self {
        room.migrate();
        let id = room.selected.clone();
        Self::for_thread(Arc::new(room), &id).expect("selected Room Thread")
    }

    pub(super) fn for_thread(room: Arc<Room>, id: &RoomThreadId) -> Option<Self> {
        let t = room.thread(id)?;
        Some(Self {
            history: t.history.clone(), generation: t.generation, turn: t.turn.cloned(), thread: id.clone(),
            active: Vec::new(), completed: Vec::new(), room,
        })
    }

    pub fn thread_id(&self) -> &RoomThreadId { &self.thread }
    pub fn room(&self) -> &Room { &self.room }
    pub fn history(&self) -> &Transcript { &self.history }
    pub fn generation(&self) -> u64 { self.generation }
    pub fn active(&self) -> Option<&TurnReservation> { self.leases().next() }
    pub fn leases(&self) -> impl Iterator<Item = &TurnReservation> {
        self.active.iter().map(|one| &one.lease)
    }

    pub fn deliveries(&self) -> &[Delivery] {
        self.turn.as_ref().map_or(&[], |turn| turn.deliveries.as_slice())
    }

    pub fn attachments(&self) -> &[Attachment] {
        self.turn.as_ref().map_or(&[], |turn| turn.attachments.as_slice())
    }

    /// Reopen only the selected grant. A peer in another Project never receives a
    /// path, even if the room itself is stored in the shared Cursio namespace.
    pub fn review(&self, lease: &TurnReservation, people: &crate::assistants::snapshot::Snapshot,
        facts: &crate::assistants::agent::Facts) -> Option<crate::assistants::handover::Preview>
    {
        use crate::assistants::handover;
        if !self.leases().any(|current| current == lease) { return None; }
        let project = self.room.member_project(people, &lease.speaker)?;
        let root = people.get(&lease.speaker)?.opening_folder(Some(project), None)?;
        let files = self.attachments().iter().map(|file| {
            let meta = std::fs::symlink_metadata(&file.path).ok()?;
            if !meta.is_file() || meta.modified().ok()? != file.modified { return None; }
            Some(handover::File { path: file.path.clone(), bytes: file.bytes })
        }).collect::<Option<Vec<_>>>()?;
        let parcel = handover::Parcel { words: self.request()?.into(), files, ..Default::default() };
        let preview = handover::show(people, &lease.speaker, "", root, parcel, facts).ok()?;
        if preview.project_id() != project { return None; }
        handover::confirm(people, &preview, "", root, facts).ok()?;
        Some(preview)
    }

    pub fn partial(&self, operation: &str) -> Option<&str> {
        self.active.iter().find(|one| one.lease.operation_id == operation).map(|one| one.partial.as_str())
    }

    pub fn update_partial(&mut self, lease: &TurnReservation, words: String) -> bool {
        let Some(one) = self.active.iter_mut().find(|one| one.lease == *lease) else { return false };
        if one.partial == words { return false; }
        one.partial = words;
        true
    }

    fn waiting(&self) -> impl Iterator<Item = &Delivery> {
        self.deliveries().iter().filter(|row| matches!(row.state, State::Queued | State::Uncertain)
            && self.partial(&row.operation_id).is_none())
    }

    pub fn pending(&self) -> usize {
        self.waiting().count() + self.active.iter().map(|one| one.mentions.len()).sum::<usize>()
    }

    pub fn next_speaker(&self) -> Option<&AssistantId> {
        self.ready().map(|row| &row.speaker)
    }

    fn ready(&self) -> Option<&Delivery> {
        self.waiting().find(|row| row.state == State::Queued && !self.deliveries().iter().any(|other|
            other.session == row.session && (other.state == State::Uncertain || self.partial(&other.operation_id).is_some())))
    }

    pub fn request(&self) -> Option<&str> {
        self.history.request(&self.turn.as_ref()?.request_id)
    }

    pub fn context(&self, lease: &TurnReservation) -> Option<String> {
        let row = self.deliveries().iter().find(|d| d.operation_id == lease.operation_id)?;
        Some(self.history.snapshot(&lease.speaker, &lease.operation_id, row.parent.as_deref()))
    }

    pub(super) fn checkpoint(&self) -> Option<RoomTurn> {
        self.turn.clone()
    }

    pub fn needs_retry(&self) -> bool {
        self.waiting().any(|row| row.state == State::Uncertain)
    }

    pub fn delivery_uncertain(&self) -> bool {
        self.deliveries().iter().any(|row| row.state == State::Uncertain)
    }

    pub fn retry(&mut self, now: u64) -> Option<TurnReservation> {
        let operation = self.waiting().find(|row| row.state == State::Uncertain)?.operation_id.clone();
        self.retry_one(&operation, now)
    }

    pub fn retry_one(&mut self, operation: &str, now: u64) -> Option<TurnReservation> {
        let row = self.waiting().find(|row| row.operation_id == operation && row.state == State::Uncertain)?;
        if self.leases().any(|lease| lease.session == row.session) { return None; }
        self.activate(operation, now)
    }

    /// Apply the committed roster before dispatch. Return the lease whose running work must be stopped.
    pub fn sync(&mut self, room: &Room) -> Result<Option<TurnReservation>, DeliveryError> {
        self.sync_all(room).map(|leases| leases.into_iter().next())
    }

    /// Parallel hosts stop every returned lease, including siblings removed in the same edit.
    pub fn sync_all(&mut self, room: &Room) -> Result<Vec<TurnReservation>, DeliveryError> {
        if !room.valid() { return Err(DeliveryError::Stale); }
        self.sync_snapshot(Arc::new(room.clone()))
    }

    /// The store has validated this revision on the writer. Do not rescan
    /// every transcript on the window thread for each open composer.
    pub(super) fn sync_snapshot(&mut self, snapshot: Arc<Room>) -> Result<Vec<TurnReservation>, DeliveryError> {
        let room = snapshot.as_ref();
        if room.id != self.room.id || room.project_id != self.room.project_id
            || room.revision < self.room.revision
            || (room.revision == self.room.revision && !Arc::ptr_eq(&snapshot, &self.room) && room != self.room.as_ref())
        {
            return Err(DeliveryError::Stale);
        }
        if room.thread(&self.thread).ok_or(DeliveryError::Stale)?.generation > self.generation {
            // Another owner has superseded these leases, including a committed Stop.
            let cancelled = self.cancel_where(|_| true);
            *self = Self::for_thread(snapshot, &self.thread).ok_or(DeliveryError::Stale)?;
            return Ok(cancelled);
        }
        self.room = snapshot.clone();
        if room.archived {
            return Ok(self.interrupt());
        }
        if let Some(turn) = &mut self.turn {
            turn.retain(&room.members);
            if turn.deliveries.is_empty() { self.turn = None; }
        }
        for turn in &mut self.active {
            turn.mentions.retain(|item| room.members.contains(&item.speaker));
        }
        Ok(self.cancel_where(|lease| !room.members.contains(&lease.speaker)))
    }

    fn cancel_where(&mut self, cancel: impl Fn(&TurnReservation) -> bool) -> Vec<TurnReservation> {
        let mut stopped = Vec::new();
        self.active.retain(|turn| {
            if !cancel(&turn.lease) { return true }
            stopped.push(turn.lease.clone());
            false
        });
        stopped
    }

    pub fn expire(&mut self, now: u64) -> Option<TurnReservation> {
        let stopped = self.cancel_where(|lease| now >= lease.expires_ms);
        for lease in &stopped {
            if let Some(row) = self.row_mut(lease) && row.state == State::Queued { row.state = State::Skipped; }
        }
        stopped.into_iter().next()
    }

    pub fn reserve(&mut self, speaker: AssistantId, request_id: &str, text: &str, now: u64)
        -> Result<TurnReservation, DeliveryError>
    {
        self.start(&[speaker], request_id, text, now, self.room.members.clone(), Vec::new())
    }

    fn start(&mut self, targets: &[AssistantId], request: &str, text: &str, now: u64,
        audience: Vec<AssistantId>, attachments: Vec<Attachment>) -> Result<TurnReservation, DeliveryError>
    {
        self.expire(now);
        if !self.active.is_empty() || self.pending() > 0 { return Err(DeliveryError::Busy); }
        if self.room.archived || targets.is_empty() || targets.iter().any(|id| !self.room.members.contains(id))
            || targets.iter().collect::<HashSet<_>>().len() != targets.len() || request.trim().is_empty()
            || request.len() > 200 || text.trim().is_empty() || text.len() > 16384 || attachments.len() > 8
        {
            return Err(DeliveryError::Unavailable);
        }
        let mut deliveries = Vec::new();
        for speaker in targets {
            let id = RoomId::fresh().ok_or(DeliveryError::Unavailable)?;
            let session = self.room.session_at(&self.thread, speaker, self.history.dividers().len());
            deliveries.push(Delivery::root(speaker.clone(), id.as_str().into(), self.generation, session));
        }
        self.completed.clear();
        let mut turn = RoomTurn::new(request.into(), deliveries, audience);
        turn.attachments = attachments;
        self.history.append(RoomEntry {
            sender: Sender::User, timestamp: now, text: text.to_owned(), turn_id: request.to_owned(),
        });
        self.history.restrict(if turn.audience.is_empty() { targets } else { &turn.audience });
        self.turn = Some(turn);
        self.next_ready(now).ok_or(DeliveryError::Unavailable)
    }

    pub fn address(&mut self, targets: &[AssistantId], request: &str, text: &str, now: u64)
        -> Result<TurnReservation, DeliveryError>
    {
        self.start(targets, request, text, now, Vec::new(), Vec::new())
    }

    pub fn address_parallel(&mut self, targets: &[AssistantId], request: &str, text: &str, now: u64)
        -> Result<Vec<TurnReservation>, DeliveryError>
    {
        self.address(targets, request, text, now)?;
        self.fill_ready(now);
        Ok(self.leases().cloned().collect())
    }

    /// The parser distinguishes a general discussion from a list of private addresses,
    /// even if those addresses happen to name every member.
    pub fn post(&mut self, names: &[(AssistantId, String)], request: &str, text: &str, now: u64,
        attachments: Vec<Attachment>) -> Result<(), DeliveryError>
    {
        let (targets, general) = super::mentions::route(text, names, &self.room.reply_mode).ok_or(DeliveryError::Unavailable)?;
        let audience = if general { targets.clone() } else { Vec::new() };
        self.start(&targets, request, text, now, audience, attachments)?;
        self.fill_ready(now);
        Ok(())
    }

    fn row_mut(&mut self, lease: &TurnReservation) -> Option<&mut Delivery> {
        self.turn.as_mut()?.deliveries.iter_mut().find(|row| row.operation_id == lease.operation_id
            && row.generation == lease.generation)
    }

    pub fn sending(&mut self, lease: &TurnReservation) -> Result<(), DeliveryError> {
        if !self.leases().any(|one| one == lease) { return Err(DeliveryError::Stale); }
        self.row_mut(lease).ok_or(DeliveryError::Stale)?.state = State::Uncertain;
        Ok(())
    }

    pub fn skip(&mut self, lease: &TurnReservation) {
        if self.active.iter().any(|one| one.lease == *lease) {
            self.active.retain(|one| one.lease != *lease);
            if let Some(row) = self.row_mut(lease) && row.state == State::Queued { row.state = State::Skipped; }
        }
    }

    fn activate(&mut self, operation: &str, now: u64) -> Option<TurnReservation> {
        if self.active.len() >= PARALLEL_LIMIT { return None; }
        let turn = self.turn.as_mut()?;
        let row = turn.deliveries.iter_mut().find(|row| row.operation_id == operation)?;
        self.generation = self.generation.checked_add(1)?;
        row.generation = self.generation;
        let lease = TurnReservation {
            speaker: row.speaker.clone(), request_id: turn.request_id.clone(), generation: self.generation,
            operation_id: row.operation_id.clone(), session: row.session.clone(), expires_ms: now.saturating_add(300_000),
        };
        self.active.push(Active { lease: lease.clone(), mentions: Vec::new(), partial: String::new() });
        Some(lease)
    }

    /// Only fill the slots available at entry. Preparation, retries and completions
    /// happen on later ticks, even when a session never becomes ready.
    pub fn fill_ready(&mut self, now: u64) -> bool {
        let before = self.active.len();
        for _ in before..PARALLEL_LIMIT {
            if self.next_ready(now).is_none() { break; }
        }
        self.active.len() != before
    }

    pub fn next_ready(&mut self, now: u64) -> Option<TurnReservation> {
        if self.active.len() >= PARALLEL_LIMIT { return None; }
        let operation = self.ready()?.operation_id.clone();
        self.activate(&operation, now)
    }

    pub fn next_turn(&mut self, now: u64) -> Option<TurnReservation> {
        self.expire(now);
        if !self.active.is_empty() { return None; }
        self.next_ready(now)
    }

    pub fn mention(&mut self, lease: &TurnReservation, peer: AssistantId, now: u64) -> Result<(), DeliveryError> {
        if now >= lease.expires_ms { return Err(DeliveryError::Stale); }
        let turn = self.turn.as_ref().ok_or(DeliveryError::Stale)?;
        if !turn.audience.contains(&peer) || !self.room.members.contains(&peer) {
            return Err(if turn.deliveries.iter().any(|row| row.speaker == peer) {
                DeliveryError::Duplicate
            } else { DeliveryError::Unavailable });
        }
        let source = turn.deliveries.iter().find(|row| row.operation_id == lease.operation_id).ok_or(DeliveryError::Stale)?;
        let chain = source.chain.extend(&peer).map_err(DeliveryError::Handoff)?;
        // One handoff per (request, recipient), distinct from the original fan-out.
        if turn.deliveries.iter().any(|row| row.parent.is_some() && row.speaker == peer)
            || self.active.iter().flat_map(|one| &one.mentions).any(|row| row.speaker == peer)
        {
            return Err(DeliveryError::Duplicate);
        }
        let one = self.active.iter_mut().find(|one| one.lease == *lease).ok_or(DeliveryError::Stale)?;
        let id = RoomId::fresh().ok_or(DeliveryError::Unavailable)?;
        let session = self.room.session_at(&self.thread, &peer, self.history.dividers().len());
        let mut row = Delivery::root(peer, id.as_str().into(), self.generation, session);
        row.parent = Some(lease.operation_id.clone());
        row.chain = chain;
        one.mentions.push(row);
        Ok(())
    }

    pub fn finish_reply(&mut self, lease: &TurnReservation, text: &str, names: &[(AssistantId, String)], now: u64)
        -> Result<(), DeliveryError>
    {
        for peer in super::mentions::handoffs(text, names) {
            let _ = self.mention(lease, peer, now);
        }
        self.finish(lease, text, now)
    }

    pub fn finish(&mut self, lease: &TurnReservation, text: &str, now: u64) -> Result<(), DeliveryError> {
        let state = if text.trim().is_empty() { State::NoReply } else { State::Confirmed };
        self.settle(lease, state, text, now)
    }

    pub fn failed(&mut self, lease: &TurnReservation, now: u64) -> Result<(), DeliveryError> {
        self.settle(lease, State::Failed, "", now)
    }

    fn settle(&mut self, lease: &TurnReservation, state: State, text: &str, now: u64) -> Result<(), DeliveryError> {
        if now >= lease.expires_ms { return Err(DeliveryError::Stale); }
        let index = self.active.iter().position(|turn| turn.lease == *lease).ok_or(DeliveryError::Stale)?;
        self.row_mut(lease).ok_or(DeliveryError::Stale)?.state = state;
        let one = self.active.remove(index);
        if state != State::Confirmed { return Ok(()); }
        let short = crate::graphemes::head_bytes(text.trim(), 160).split_whitespace().collect::<Vec<_>>().join(" ");
        self.completed.push((lease.clone(), short));
        self.history.append(RoomEntry {
            sender: Sender::Assistant(lease.speaker.clone()), timestamp: now, text: text.to_owned(),
            turn_id: lease.operation_id.clone(),
        });
        let turn = self.turn.as_mut().ok_or(DeliveryError::Stale)?;
        turn.deliveries.extend(one.mentions);
        Ok(())
    }

    /// A recap is derived data, never another message that could trigger a handoff.
    pub fn recap(&self) -> Option<RoomRecap> {
        if !self.active.is_empty() || self.pending() != 0 || self.completed.len() < 2 { return None }
        let mut rows = self.completed.iter().collect::<Vec<_>>();
        rows.sort_by_key(|row| row.0.generation);
        let replies = rows.iter().take(6).map(|(lease, text)| (lease.speaker.clone(), text.clone())).collect();
        Some(RoomRecap {
            request_id: rows[0].0.request_id.clone(),
            replies, omitted: rows.len().saturating_sub(6),
        })
    }

    pub fn stop_room(&mut self) -> Option<TurnReservation> {
        self.interrupt().into_iter().next()
    }

    /// A new human turn invalidates all leases before the host cancels their underlying jobs.
    pub fn interrupt(&mut self) -> Vec<TurnReservation> {
        self.completed.clear();
        self.generation = self.generation.saturating_add(1);
        if let Some(turn) = &mut self.turn {
            for row in &mut turn.deliveries {
                if matches!(row.state, State::Queued | State::Uncertain) { row.state = State::Stopped; }
            }
        }
        self.active.drain(..).map(|turn| turn.lease).collect()
    }

    pub fn new_topic(&mut self, divider: TopicDivider) -> Result<Vec<TurnReservation>, DeliveryError> {
        if self.room.archived { return Err(DeliveryError::Unavailable) }
        let stopped = self.interrupt();
        self.turn = None;
        self.history.new_topic(divider);
        Ok(stopped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_rooms::{mentions::recipients, record::RoomId};
    use crate::assistants::id::ProjectId;
    use std::path::Path;

    fn broadcast(count: usize) -> RoomCoordinator {
        let names = (0..count).map(|i| (AssistantId::fresh(|_| false).unwrap(), format!("bot{i}"))).collect::<Vec<_>>();
        let members = names.iter().map(|(id, _)| id.clone()).collect();
        let mut turns = RoomCoordinator::new(Room::new(RoomId::fresh().unwrap(), "Review", ProjectId::of("", Path::new("repo")), members));
        turns.post(&names, "r", "че бандиты", 1, Vec::new()).unwrap();
        turns
    }

    #[test]
    fn stalled_broadcast_does_not_reissue_a_speaker_or_spin_after_failure() {
        for count in [2, PARALLEL_LIMIT + 2] {
            let mut turns = broadcast(count);
            let leases = turns.leases().cloned().collect::<Vec<_>>();
            assert_eq!(leases.len(), count.min(PARALLEL_LIMIT));
            let generation = turns.generation();
            for tick in 2..16 {
                assert!(!turns.fill_ready(tick));
                assert!(turns.next_ready(tick).is_none());
                assert_eq!(turns.generation(), generation);
            }
            turns.skip(&leases[0]); // Missing session.
            turns.failed(&leases[1], 17).unwrap();
            assert_eq!(turns.fill_ready(18), count > PARALLEL_LIMIT);
            assert!(turns.leases().all(|l| !leases[..2].contains(l)));
            turns.expire(300_019);
            assert!(turns.active().is_none());
            assert_eq!(turns.pending(), 0);
            assert!(!turns.fill_ready(300_020));
        }
    }

    #[test]
    fn stop_all_invalidates_preparing_sent_and_waiting_speakers_at_once() {
        let mut turns = broadcast(PARALLEL_LIMIT + 1);
        let leases = turns.leases().cloned().collect::<Vec<_>>();
        turns.sending(&leases[0]).unwrap();
        assert_eq!(turns.interrupt(), leases);
        assert!(turns.active().is_none());
        assert_eq!(turns.pending(), 0);
        assert!(turns.deliveries().iter().all(|d| d.state == State::Stopped));
        for lease in leases {
            assert_eq!(turns.sending(&lease), Err(DeliveryError::Stale));
            assert_eq!(turns.finish(&lease, "late", 3), Err(DeliveryError::Stale));
        }
        assert!(!turns.fill_ready(4));
    }

    #[test]
    fn directed_parallel_replies_cannot_widen_the_audience_or_outlive_an_interrupt() {
        let names = ["A", "B", "C"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        let members = recipients("@all", &names).unwrap();
        let room = Room::new(RoomId::fresh().unwrap(), "Review", ProjectId::of("", Path::new("repo")), members.clone());
        let mut turns = RoomCoordinator::new(room);
        let text = "@A @B review";
        let targets = recipients(text, &names).unwrap();
        let leases = turns.address_parallel(&targets, "r", text, 0).unwrap();
        assert_eq!(leases.len(), 2);
        assert_eq!(turns.mention(&leases[0], members[2].clone(), 1), Err(DeliveryError::Unavailable));
        assert_eq!(turns.mention(&leases[0], members[1].clone(), 1), Err(DeliveryError::Duplicate));
        turns.finish(&leases[1], "@A", 2).unwrap();
        assert!(turns.recap().is_none());
        turns.finish(&leases[0], "@B", 3).unwrap();
        assert_eq!(turns.recap().unwrap().replies, vec![(members[0].clone(), "@B".into()), (members[1].clone(), "@A".into())]);
        assert!(turns.next_turn(4).is_none());
        let running = turns.address_parallel(&members, "again", "@all", 5).unwrap();
        let topic = TopicDivider::from_command("/new", None, 6).unwrap();
        assert_eq!(turns.new_topic(topic).unwrap(), running);
        let next = turns.reserve(members[0].clone(), "again", "resume", 6).unwrap();
        for old in running {
            assert_eq!(turns.finish(&old, "late", 7), Err(DeliveryError::Stale));
        }
        assert_eq!(turns.active(), Some(&next));
        assert!(turns.recap().is_none());
        assert_eq!(turns.history().search("late").count(), 0);
    }
}
