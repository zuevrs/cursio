//! Keep receipts in the same commit as the decisions. A removal must never
//! leave a second copy of the person's words in the journal.
use super::{Fault, book::Book, record::Decision, words};
use crate::assistants::id::{AssistantId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const LIMIT: usize = 512;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Groups {
    pub names: BTreeSet<String>,
    pub assignments: BTreeMap<String, String>,
}

fn key(owner: &AssistantId) -> String {
    format!("topics.{}", owner.as_str())
}

pub(super) fn normalized(text: &str) -> String {
    words::key(text).trim_end_matches(['.', '!', '。']).trim_end().to_owned()
}

fn suppression(owner: &AssistantId, project: &ProjectId, text: &str) -> String {
    let digest = crate::sha256::hex(normalized(text).as_bytes());
    format!("removed.{}.{}.{digest}", owner.as_str(), project.as_str())
}

impl Book {
    pub(super) fn suppress(&mut self, one: &Decision) {
        self.other.insert(suppression(&one.owner, &one.project, &one.text), Value::Bool(true));
    }

    pub(crate) fn check_proposal(&self, owner: &AssistantId, project: &ProjectId, text: &str) -> Result<(), Fault> {
        if self.other.contains_key(&suppression(owner, project, text)) {
            return Err(Fault::Scope("This decision was removed. Save it yourself to restore it."));
        }
        Ok(())
    }

    pub(super) fn restore_words(&mut self, owner: &AssistantId, project: &ProjectId, text: &str) {
        self.dirty |= self.other.remove(&suppression(owner, project, text)).is_some();
    }

    pub(super) fn same_groups(&self, other: &Book, owner: &AssistantId) -> bool {
        let field = key(owner);
        self.other.get(&field) == other.other.get(&field)
    }

    pub(crate) fn groups(&self, owner: &AssistantId) -> Result<Option<Groups>, Fault> {
        self.other.get(&key(owner)).map(|data| serde_json::from_value(data.clone())
            .map_err(|_| Fault::Unreadable("Invalid topic index".into()))).transpose()
    }

    pub(crate) fn set_groups(&mut self, owner: &AssistantId, before: &Groups, after: &Groups, now: u64) -> Result<(), Fault> {
        if self.groups(owner)?.as_ref().is_some_and(|current| current != before) {
            return Err(Fault::Stale { revision: self.revision });
        }
        let mut moves = Vec::new();
        for row in self.all().iter().filter(|row| row.owner == *owner) {
            let from = before.assignments.get(row.id.as_str());
            let to = after.assignments.get(row.id.as_str());
            if from != to {
                moves.push(json!({"kind":"move", "decision":row.id, "assistant":owner, "project":row.project,
                    "from":from, "to":to}));
            }
        }
        for entry in moves {
            self.append(entry, now)?;
        }
        self.other.insert(key(owner), json!(after));
        self.dirty = true;
        Ok(())
    }

    pub(super) fn append(&mut self, mut entry: Value, now: u64) -> Result<(), Fault> {
        entry["at"] = now.into();
        entry["revision"] = self.revision.checked_add(1).ok_or(Fault::TooBig)?.into();
        let log = self.other.entry("memory_journal").or_insert_with(|| json!([]))
            .as_array_mut().ok_or_else(|| Fault::Unreadable("Invalid memory journal".into()))?;
        log.push(entry);
        log.drain(..log.len().saturating_sub(LIMIT));
        Ok(())
    }

    pub(super) fn record_changes(&mut self, before: &[Decision], now: u64) -> Result<(), Fault> {
        let mut old = before.iter().map(|one| (&one.id, one)).collect::<BTreeMap<_, _>>();
        let mut events = Vec::new();
        for one in self.all() {
            let kind = match old.remove(&one.id) {
                None => "add",
                Some(previous) if previous == one => continue,
                Some(_) => "edit",
            };
            events.push(json!({"kind":kind, "assistant":one.owner, "project":one.project,
                "decision":one.id, "state":one.state, "version":one.revision}));
        }
        for one in old.into_values() {
            if let Some(assignments) = self.other.get_mut(&key(&one.owner))
                .and_then(|v| v.get_mut("assignments")).and_then(Value::as_object_mut)
            {
                assignments.remove(one.id.as_str());
            }
            events.push(json!({"kind":"remove", "assistant":one.owner, "project":one.project,
                "decision":one.id, "state":one.state, "version":one.revision}));
        }
        for event in events {
            self.append(event, now)?;
        }
        Ok(())
    }
}
