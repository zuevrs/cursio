//! The runtime owns one coordinator per room. Only a finished reply releases its mentions for dispatch.

use super::record::{HandoffChain, HandoffError, Room, RoomTurn, TurnReservation};
use super::transcript::{RoomEntry, Sender, TopicDivider, Transcript};
use crate::assistants::id::AssistantId;
use std::collections::{HashSet, VecDeque};

#[derive(Debug, Eq, PartialEq)]
pub enum DeliveryError {
    Busy,
    Unavailable,
    Stale,
    Duplicate,
    Handoff(HandoffError),
}

struct Pending {
    speaker: AssistantId,
    request_id: String,
    chain: HandoffChain,
}

struct Active {
    lease: TurnReservation,
    chain: HandoffChain,
    mentions: Vec<Pending>,
}

/// One short excerpt per speaker, in dispatch order even when replies race.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoomRecap {
    pub request_id: String,
    pub replies: Vec<(AssistantId, String)>,
    pub omitted: usize,
}

pub struct RoomCoordinator {
    room: Room,
    generation: u64,
    active: Vec<Active>,
    addressed: bool,
    completed: Vec<(TurnReservation, String)>,
    queue: VecDeque<Pending>,
    // A fan-out may reach the same peer along several paths. Admit it once per request.
    admitted: HashSet<AssistantId>,
    history: Transcript,
}

impl RoomCoordinator {
    pub fn new(room: Room) -> Self {
        // Old leases belong to the previous owner. Reissue even the first
        // unsent recipient with a new generation and a fresh deadline.
        let mut queue = VecDeque::new();
        if let Some(turn) = &room.turn {
            for id in &turn.remaining {
                queue.push_back(Pending {
                    speaker: id.clone(), request_id: turn.request_id.clone(), chain: HandoffChain::start(id.clone()),
                });
            }
        }
        Self {
            history: room.history.clone(),
            generation: room.turn.as_ref().map_or(0, |turn| turn.generation),
            active: Vec::new(),
            addressed: room.turn.is_some(),
            completed: Vec::new(),
            admitted: queue.iter().map(|item| item.speaker.clone()).collect(),
            queue,
            room,
        }
    }

    pub fn room(&self) -> &Room {
        &self.room
    }

    pub fn active(&self) -> Option<&TurnReservation> {
        self.active.first().map(|turn| &turn.lease)
    }

    pub fn pending(&self) -> usize {
        self.queue.len() + self.active.iter().map(|turn| turn.mentions.len()).sum::<usize>()
    }

    pub fn next_speaker(&self) -> Option<&AssistantId> {
        self.queue.front().map(|item| &item.speaker)
    }

    pub fn request(&self) -> Option<&str> {
        let id = self.active().map(|lease| &lease.request_id).or_else(|| self.queue.front().map(|item| &item.request_id))?;
        self.history.request(id)
    }

    /// The serial room host saves the transcript and its remaining audience together.
    pub(super) fn checkpoint(&self, sending: bool) -> Result<Option<RoomTurn>, DeliveryError> {
        if self.active.len() > 1 || (sending && self.active.is_empty()) {
            return Err(DeliveryError::Busy);
        }
        let Some(request_id) = self.active().map(|lease| &lease.request_id)
            .or_else(|| self.queue.front().map(|item| &item.request_id)) else { return Ok(None) };
        if !self.addressed { return Err(DeliveryError::Unavailable); }
        let remaining = self.active().map(|lease| lease.speaker.clone()).into_iter()
            .chain(self.queue.iter().map(|item| item.speaker.clone())).collect();
        let uncertain = sending || self.delivery_uncertain();
        Ok(Some(RoomTurn { request_id: request_id.clone(), generation: self.generation, remaining, uncertain }))
    }

    /// Keep a retry uncertain until it has a receipt, even if its Thread
    /// refuses to open or still has the original request in progress.
    pub fn delivery_uncertain(&self) -> bool {
        let first = self.active().map(|lease| &lease.speaker).or_else(|| self.next_speaker());
        self.room.turn.as_ref().is_some_and(|turn| turn.uncertain && turn.remaining.first() == first)
    }

    pub fn needs_retry(&self) -> bool {
        self.active.is_empty() && self.delivery_uncertain()
    }

    /// Only an explicit user action can reissue a possibly delivered message.
    pub fn retry(&mut self, now: u64) -> Option<TurnReservation> {
        if !self.needs_retry() { return None; }
        let item = self.queue.pop_front()?;
        Some(self.activate(item, now))
    }

    pub fn history(&self) -> &Transcript {
        &self.history
    }

    /// Apply the committed roster before dispatch. Return the lease whose running work must be stopped.
    pub fn sync(&mut self, room: &Room) -> Result<Option<TurnReservation>, DeliveryError> {
        self.sync_all(room).map(|leases| leases.into_iter().next())
    }

    /// Parallel hosts stop every returned lease, including siblings removed in the same edit.
    pub fn sync_all(&mut self, room: &Room) -> Result<Vec<TurnReservation>, DeliveryError> {
        if room.id != self.room.id || room.project_id != self.room.project_id
            || room.revision < self.room.revision || !room.valid()
            || (room.revision == self.room.revision && room != &self.room)
        {
            return Err(DeliveryError::Stale);
        }
        self.room = room.clone();
        if room.archived {
            return Ok(self.interrupt());
        }
        self.queue.retain(|item| room.members.contains(&item.speaker));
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
        self.cancel_where(|lease| now >= lease.expires_ms).into_iter().next()
    }

    pub fn reserve(&mut self, speaker: AssistantId, request_id: &str, text: &str, now: u64)
        -> Result<TurnReservation, DeliveryError>
    {
        self.expire(now);
        if !self.active.is_empty() || !self.queue.is_empty() {
            return Err(DeliveryError::Busy);
        }
        if self.room.archived || !self.room.members.contains(&speaker)
            || request_id.trim().is_empty() || request_id.len() > 200
        {
            return Err(DeliveryError::Unavailable);
        }
        self.admitted.clear();
        self.addressed = false;
        self.completed.clear();
        self.admitted.insert(speaker.clone());
        let item = Pending {
            chain: HandoffChain::start(speaker.clone()),
            speaker,
            request_id: request_id.to_owned(),
        };
        let lease = self.activate(item, now);
        self.history.append(RoomEntry {
            sender: Sender::User, timestamp: now, text: text.to_owned(), turn_id: request_id.to_owned(),
        });
        Ok(lease)
    }

    /// All recipients of a human message are roots. A failed speaker must not
    /// withdraw the other recipients. Replies never create a second broadcast.
    pub fn address(&mut self, targets: &[AssistantId], request: &str, text: &str, now: u64)
        -> Result<TurnReservation, DeliveryError>
    {
        let (first, rest) = targets.split_first().ok_or(DeliveryError::Unavailable)?;
        if targets.iter().any(|id| !self.room.members.contains(id))
            || targets.iter().collect::<HashSet<_>>().len() != targets.len()
        {
            return Err(DeliveryError::Unavailable);
        }
        let lease = self.reserve(first.clone(), request, text, now)?;
        self.addressed = true;
        for peer in rest {
            self.admitted.insert(peer.clone());
            self.queue.push_back(Pending {
                speaker: peer.clone(), request_id: request.to_owned(), chain: HandoffChain::start(peer.clone()),
            });
        }
        Ok(lease)
    }

    /// Parallelism is opt-in. The serial host continues to use address and next_turn.
    pub fn address_parallel(&mut self, targets: &[AssistantId], request: &str, text: &str, now: u64)
        -> Result<Vec<TurnReservation>, DeliveryError>
    {
        let mut leases = vec![self.address(targets, request, text, now)?];
        while let Some(item) = self.queue.pop_front() {
            leases.push(self.activate(item, now));
        }
        Ok(leases)
    }

    pub fn skip(&mut self, lease: &TurnReservation) {
        self.active.retain(|turn| turn.lease != *lease);
    }

    fn activate(&mut self, item: Pending, now: u64) -> TurnReservation {
        self.generation += 1;
        let lease = TurnReservation {
            speaker: item.speaker,
            request_id: item.request_id,
            generation: self.generation,
            expires_ms: now.saturating_add(300_000),
        };
        self.active.push(Active { lease: lease.clone(), chain: item.chain, mentions: Vec::new() });
        lease
    }

    pub fn next_turn(&mut self, now: u64) -> Option<TurnReservation> {
        self.expire(now);
        if !self.active.is_empty() || self.needs_retry() {
            return None;
        }
        let item = self.queue.pop_front()?;
        Some(self.activate(item, now))
    }

    /// The caller resolves an explicit @mention against the room roster, never against context text.
    pub fn mention(&mut self, lease: &TurnReservation, peer: AssistantId, now: u64) -> Result<(), DeliveryError> {
        self.expire(now);
        let turn = self.active.iter_mut().find(|turn| turn.lease == *lease).ok_or(DeliveryError::Stale)?;
        if !self.room.members.contains(&peer) || (self.addressed && !self.admitted.contains(&peer)) {
            return Err(DeliveryError::Unavailable);
        }
        let chain = turn.chain.extend(&peer).map_err(DeliveryError::Handoff)?;
        if !self.admitted.insert(peer.clone()) {
            return Err(DeliveryError::Duplicate);
        }
        turn.mentions.push(Pending { speaker: peer, request_id: lease.request_id.clone(), chain });
        Ok(())
    }

    pub fn finish(&mut self, lease: &TurnReservation, text: &str, now: u64) -> Result<(), DeliveryError> {
        self.expire(now);
        let index = self.active.iter().position(|turn| turn.lease == *lease).ok_or(DeliveryError::Stale)?;
        let turn = self.active.remove(index);
        let short = crate::graphemes::head_bytes(text.trim(), 160).split_whitespace().collect::<Vec<_>>().join(" ");
        self.completed.push((lease.clone(), short));
        self.history.append(RoomEntry {
            sender: Sender::Assistant(lease.speaker.clone()), timestamp: now, text: text.to_owned(),
            turn_id: format!("{}:{}", lease.request_id, lease.generation),
        });
        self.queue.extend(turn.mentions);
        Ok(())
    }

    /// A recap is derived data, never another message that could trigger a handoff.
    pub fn recap(&self) -> Option<RoomRecap> {
        if !self.active.is_empty() || !self.queue.is_empty() || self.completed.len() < 2 { return None }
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
        self.queue.clear();
        self.admitted.clear();
        self.active.drain(..).map(|turn| turn.lease).collect()
    }

    pub fn new_topic(&mut self, divider: TopicDivider) -> Result<Vec<TurnReservation>, DeliveryError> {
        if self.room.archived { return Err(DeliveryError::Unavailable) }
        let stopped = self.interrupt();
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
