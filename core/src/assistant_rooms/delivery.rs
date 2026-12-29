//! The runtime owns one coordinator per room. Only a finished reply releases its mentions for dispatch.

use super::record::{HandoffChain, HandoffError, Room, TurnReservation};
use super::transcript::{RoomEntry, Sender, Transcript};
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

pub struct RoomCoordinator {
    room: Room,
    generation: u64,
    active: Option<Active>,
    queue: VecDeque<Pending>,
    // A fan-out may reach the same peer along several paths. Admit it once per request.
    admitted: HashSet<AssistantId>,
    history: Transcript,
}

impl RoomCoordinator {
    pub fn new(room: Room) -> Self {
        Self {
            history: room.history.clone(),
            room,
            generation: 0,
            active: None,
            queue: VecDeque::new(),
            admitted: HashSet::new(),
        }
    }

    pub fn room(&self) -> &Room {
        &self.room
    }

    pub fn active(&self) -> Option<&TurnReservation> {
        self.active.as_ref().map(|turn| &turn.lease)
    }

    pub fn pending(&self) -> usize {
        self.queue.len() + self.active.as_ref().map_or(0, |turn| turn.mentions.len())
    }

    pub fn history(&self) -> &Transcript {
        &self.history
    }

    /// Apply the committed roster before dispatch. Return the lease whose running work must be stopped.
    pub fn sync(&mut self, room: &Room) -> Result<Option<TurnReservation>, DeliveryError> {
        if room.id != self.room.id || room.project_id != self.room.project_id
            || room.revision < self.room.revision || !room.valid()
            || (room.revision == self.room.revision && room != &self.room)
        {
            return Err(DeliveryError::Stale);
        }
        self.room = room.clone();
        if room.archived {
            return Ok(self.stop_room());
        }
        self.queue.retain(|item| room.members.contains(&item.speaker));
        if let Some(turn) = &mut self.active {
            if !room.members.contains(&turn.lease.speaker) {
                return Ok(self.active.take().map(|turn| turn.lease));
            }
            turn.mentions.retain(|item| room.members.contains(&item.speaker));
        }
        Ok(None)
    }

    pub fn expire(&mut self, now: u64) -> Option<TurnReservation> {
        if self.active().is_some_and(|lease| now >= lease.expires_ms) {
            return self.active.take().map(|turn| turn.lease);
        }
        None
    }

    pub fn reserve(&mut self, speaker: AssistantId, request_id: &str, text: &str, now: u64)
        -> Result<TurnReservation, DeliveryError>
    {
        self.expire(now);
        if self.active.is_some() || !self.queue.is_empty() {
            return Err(DeliveryError::Busy);
        }
        if self.room.archived || !self.room.members.contains(&speaker)
            || request_id.trim().is_empty() || request_id.len() > 200
        {
            return Err(DeliveryError::Unavailable);
        }
        self.admitted.clear();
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
        for peer in rest {
            self.admitted.insert(peer.clone());
            self.queue.push_back(Pending {
                speaker: peer.clone(), request_id: request.to_owned(), chain: HandoffChain::start(peer.clone()),
            });
        }
        Ok(lease)
    }

    pub fn skip(&mut self, lease: &TurnReservation) {
        if self.active() == Some(lease) { self.active = None; }
    }

    fn activate(&mut self, item: Pending, now: u64) -> TurnReservation {
        self.generation += 1;
        let lease = TurnReservation {
            speaker: item.speaker,
            request_id: item.request_id,
            generation: self.generation,
            expires_ms: now.saturating_add(300_000),
        };
        self.active = Some(Active { lease: lease.clone(), chain: item.chain, mentions: Vec::new() });
        lease
    }

    pub fn next_turn(&mut self, now: u64) -> Option<TurnReservation> {
        self.expire(now);
        if self.active.is_some() {
            return None;
        }
        let item = self.queue.pop_front()?;
        Some(self.activate(item, now))
    }

    /// The caller resolves an explicit @mention against the room roster, never against context text.
    pub fn mention(&mut self, lease: &TurnReservation, peer: AssistantId, now: u64) -> Result<(), DeliveryError> {
        self.expire(now);
        let turn = self.active.as_mut().filter(|turn| turn.lease == *lease).ok_or(DeliveryError::Stale)?;
        if !self.room.members.contains(&peer) {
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
        if self.active() != Some(lease) {
            return Err(DeliveryError::Stale);
        }
        let turn = self.active.take().ok_or(DeliveryError::Stale)?;
        self.history.append(RoomEntry {
            sender: Sender::Assistant(lease.speaker.clone()), timestamp: now, text: text.to_owned(),
            turn_id: format!("{}:{}", lease.request_id, lease.generation),
        });
        self.queue.extend(turn.mentions);
        Ok(())
    }

    pub fn stop_room(&mut self) -> Option<TurnReservation> {
        self.queue.clear();
        self.admitted.clear();
        self.active.take().map(|turn| turn.lease)
    }
}
