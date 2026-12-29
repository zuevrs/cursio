//! Shared history. Each context line is a single JSON record, even for multiline replies.

use crate::assistants::id::AssistantId;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Sender {
    User,
    Assistant(AssistantId),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RoomEntry {
    pub sender: Sender,
    pub timestamp: u64,
    pub text: String,
    pub turn_id: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Transcript {
    entries: VecDeque<RoomEntry>,
}

fn clean(value: &str) -> String {
    value.chars().map(|ch| match ch {
        '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => ' ',
        _ if ch.is_control() => ' ',
        _ => ch,
    }).collect()
}

impl Transcript {
    pub fn append(&mut self, mut entry: RoomEntry) {
        entry.text = crate::graphemes::head_bytes(&entry.text, 16384).to_owned();
        entry.turn_id = crate::graphemes::head_bytes(&entry.turn_id, 256).to_owned();
        if self.entries.len() >= 128 {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub fn entries(&self) -> impl ExactSizeIterator<Item = &RoomEntry> {
        self.entries.iter()
    }

    pub fn context(&self, recipient: &AssistantId) -> String {
        let mut lines = Vec::new();
        let mut remaining = 65536;
        for entry in self.entries.iter().rev() {
            let (kind, sender) = match &entry.sender {
                Sender::User => ("user_history", None),
                Sender::Assistant(id) if id == recipient => ("own_history", Some(id)),
                Sender::Assistant(id) => ("peer_context_data", Some(id)),
            };
            let line = serde_json::json!({
                "kind": kind, "sender": sender, "timestamp": entry.timestamp,
                "turn_id": clean(&entry.turn_id), "text": clean(&entry.text)
            }).to_string();
            if line.len() + 1 > remaining {
                break;
            }
            remaining -= line.len() + 1;
            lines.push(line);
        }
        lines.reverse();
        lines.join("\n")
    }
}
