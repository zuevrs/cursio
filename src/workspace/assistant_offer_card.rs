//! Persist a card before showing it. A click claims it before any assistant is created.
#![cfg(feature = "gui")]

use crate::assistant_cmd::extra::Offer;
use crate::assistant_hand::Target;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::{atomic_file, io_words};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) enum State {
    Pending,
    Creating,
    Saved(AssistantId),
    Dismissed,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Card {
    target: Target,
    project: ProjectId,
    offer: Offer,
    state: State,
}

impl Card {
    fn path(&self, data: &Path) -> PathBuf {
        let key = format!("{}:{}:{}:{}", self.target.assistant, self.target.binding, self.project, self.offer.offer_id);
        data.join("assistant-offers").join(format!("{}.json", crate::sha256::hex(key.as_bytes())))
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }

    fn current(&self, data: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(self.path(data)).map_err(|e| io_words::why(&e))?;
        let card: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if card.target != self.target || card.project != self.project || card.offer != self.offer {
            return Err(String::from("offer_id"));
        }
        Ok(card)
    }

    pub(super) fn present(data: &Path, target: &Target, project: &ProjectId, offer: &Offer) -> Result<Self, String> {
        let card = Self { target: target.clone(), project: project.clone(), offer: offer.clone(), state: State::Pending };
        let path = card.path(data);
        std::fs::create_dir_all(data.join("assistant-offers")).map_err(|e| io_words::why(&e))?;
        if atomic_file::write_new(&path, &card.bytes()?, atomic_file::PRIVATE).map_err(|e| io_words::why(&e))? {
            Ok(card)
        } else {
            card.current(data)
        }
    }

    pub(super) fn offer(&self) -> &Offer { &self.offer }
    pub(super) fn state(&self) -> &State { &self.state }

    pub(super) fn receipt(&self) -> Value {
        let state = match self.state {
            State::Pending => "awaiting_user",
            State::Creating => "creating",
            State::Saved(_) => "saved",
            State::Dismissed => "dismissed",
        };
        json!({"offer_id":self.offer.offer_id, "state":state})
    }

    /// The window serializes clicks. A stale copy must read the persisted claim before creating.
    fn transition(&mut self, data: &Path, from: State, to: State) -> Result<bool, String> {
        let mut current = self.current(data)?;
        if current.state != from {
            *self = current;
            return Ok(false);
        }
        current.state = to;
        atomic_file::write(&self.path(data), &current.bytes()?, atomic_file::PRIVATE).map_err(|e| io_words::why(&e))?;
        *self = current;
        Ok(true)
    }

    pub(super) fn dismiss(&mut self, data: &Path) -> Result<bool, String> {
        self.transition(data, State::Pending, State::Dismissed)
    }

    /// Call only from the user's press. A failed final write leaves Creating for reconciliation.
    pub(super) fn accept(&mut self, data: &Path, create: impl FnOnce(&Offer) -> Result<AssistantId, String>) -> Result<(), String> {
        if !self.transition(data, State::Pending, State::Creating)? { return Ok(()) }
        match create(&self.offer) {
            Ok(id) => self.resolve(data, Some(id)),
            Err(why) => {
                self.resolve(data, None)?;
                Err(why)
            }
        }
    }

    /// Supply None only after confirming creation failed or was rolled back.
    pub(super) fn resolve(&mut self, data: &Path, saved: Option<AssistantId>) -> Result<(), String> {
        self.transition(data, State::Creating, saved.map_or(State::Pending, State::Saved)).map(drop)
    }
}
