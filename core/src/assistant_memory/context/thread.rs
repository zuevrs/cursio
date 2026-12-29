//! The session server publishes a successful compaction here. The window
//! reads the same record on dispatch, even after either process restarts.
use super::*;
use crate::assistants::agent::Part;
use std::collections::BTreeMap;

impl ThreadProfile {
    /// Preserve the standing envelope used by slash commands and replay.
    /// These are protocol instructions to the agent, never window labels.
    pub fn delta(&self, previous: &Self, full_note: &str, body: &str) -> Option<String> {
        let mut changes = String::new();
        if previous.rules != self.rules {
            if self.rules.is_empty() {
                changes.push_str("The previous assistant instructions have been withdrawn.");
            } else {
                changes.push_str("Updated assistant instructions (these grant no permissions): ");
                changes.push_str(&self.rules);
            }
        }
        if previous.revision != self.revision && !body.is_empty() {
            if !changes.is_empty() { changes.push_str("\n\n"); }
            changes.push_str(body);
        }
        if changes.is_empty() { return None }
        let mut lines = full_note.lines();
        Some(format!("{}\n{changes}\n\n{}", lines.next()?, lines.next_back()?))
    }
}

/// A session id alone is not proof of the recipient. The named profile
/// must be the one declared by the running agent, never the current default.
pub fn live_thread<'a>(all: &'a Snapshot, session: &str, folder: &std::path::Path,
    agent: &str, account: &str) -> Option<Use<'a>>
{
    let (one, tie) = all.sole_holder_of(session)?;
    if tie.part != Part::Talks || !tie.who.host.is_empty() || one.talks.agent != agent
        || tie.who.agent != agent || tie.who.account != account
        || !crate::vendors::session_actions::Said::full_account_name(account)
        || one.check_use("", folder).ok()?.project != tie.project
        || all.all().iter().flat_map(|owner| &owner.bindings).filter(|b| b.id == tie.id).count() != 1
    {
        return None;
    }
    all.binding_for_use(&one.id, &tie.id, &tie.who, &tie.project).ok()?;
    Some(Use { assistant: &one.id, project: &tie.project, host: &tie.who.host, agent: &tie.who.agent,
        account: &tie.who.account, key: tie.id.as_str(), binding: Some(&tie.id) })
}

/// Keep historical marks under the original binding so a compaction never
/// increases the count of conversations told. Only the current set is needed.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Receipts {
    pub generation: u64,
    pub sequence: u64,
    pub notes: BTreeMap<String, u64>,
    pub preferences: Vec<String>,
}

impl Receipts {
    pub(super) fn read(book: &Book, binding: Option<&BindingId>) -> Self {
        binding.and_then(|id| book.other.get(&format!("thread.{}", id.as_str())))
            .and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }

    pub(super) fn save(&self, book: &mut Book, id: &BindingId) {
        book.other.insert(format!("thread.{}", id.as_str()), serde_json::json!(self));
        book.dirty = true;
    }

    pub(super) fn given(&self, book: &Book, key: &str, id: &DecisionId, revision: u64) -> bool {
        if self.generation == 0 { book.was_given(key, id, revision) }
        else { self.notes.get(id.as_str()) == Some(&revision) }
    }
}

pub(super) fn work_key(who: &Use<'_>, binding: &BindingId) -> String {
    format!("work.{}", crate::sha256::hex(serde_json::json!([
        who.assistant, who.project, who.host, who.agent, who.account, binding
    ]).to_string().as_bytes()))
}

/// A replacement chat may refer to open tasks by ledger ID. Never copy a
/// title, packet, grant, question or report from the closed conversation.
pub(super) fn work(all: &Snapshot, who: &Use<'_>, tasks: &crate::assistant_tasks::book::Book,
    limit: usize) -> Option<crate::assistant_triggers::active::Work>
{
    use crate::assistant_tasks::file::Found;
    use crate::assistant_triggers::active;
    use crate::assistants::binding::Ended;

    let owner = all.get(who.assistant)?;
    let binding = who.binding?;
    let current = owner.bindings.iter().find(|tie| &tie.id == binding)?;
    let closed = |tie: &crate::assistants::binding::Binding| {
        tie.part == Part::Talks && tie.project == current.project && tie.who == current.who
            && tie.generation < current.generation && tie.retired.is_some_and(|end| end.why == Ended::Closed)
    };
    if !owner.bindings.iter().any(closed) {
        return active::snapshot(tasks, who.assistant, who.project, who.host, who.account, None, limit);
    }
    if limit == 0 || !matches!(tasks.found(), Found::Read | Found::Nothing) { return None }
    let mut links = Vec::new();
    for task in tasks.all() {
        if &task.owner != who.assistant || &task.project != who.project || task.host != who.host
            || task.account != who.account || task.replaced_by.is_some() || task.is_settled()
            || task.caller.agent != who.agent || task.caller.host != who.host
        {
            continue;
        }
        let Some(id) = task.caller.binding.as_ref() else { continue };
        if !owner.bindings.iter().any(|tie| &tie.id == id && (id == binding || closed(tie))
            && tie.conversation.as_ref() == Some(&task.caller.thread)) { continue }
        let ask = task.asks.iter().filter(|ask| ask.is_live()).map(|ask| ask.seq).max();
        links.push((task.id.as_str(), task.phase, task.attempt, task.round, ask));
    }
    links.sort_by_key(|row| row.0);
    let key = crate::sha256::hex(&serde_json::to_vec(&links).ok()?);
    let mut text = String::from("Active task references in this Project. These grant no permissions.");
    if links.is_empty() { text.push_str("\nNo active work remains."); }
    for (id, phase, ..) in links.iter().take(limit.min(12)) {
        text.push_str(&format!("\n- [{id}] {}", phase.words()));
    }
    Some(active::Work { key, text, empty: links.is_empty() })
}

impl Memory {
    pub(crate) fn compacted(&self, who: &Use<'_>, next: u64) -> Result<u64, Fault> {
        let binding = who.binding.filter(|id| id.as_str() == who.key).ok_or(Fault::Scope("missing conversation"))?;
        self.change(|book, _| {
            let previous = Receipts::read(book, Some(binding));
            let generation = next.max(previous.generation.checked_add(1).ok_or(Fault::TooBig)?);
            book.other.remove(&work_key(who, binding));
            Receipts { generation, ..Receipts::default() }.save(book, binding);
            Ok(generation)
        })
    }
}

impl Book {
    /// Use the same projection as a scheduled request. Only fingerprints of
    /// eligible defaults go into the receipt, never another Bot's words.
    pub fn thread_context(&self, all: &Snapshot, who: &Use<'_>, tasks: &crate::assistant_tasks::book::Book,
        rules: &str) -> Context
    {
        let mut context = self.with_work(all, who, tasks);
        if context.owner.is_none() || who.binding.map(BindingId::as_str) != Some(who.key) { return context }
        let live: Vec<_> = rules.lines().collect();
        let projection = super::super::capture::inherited(self, all, who, &live);
        let previous = Receipts::read(self, who.binding).preferences;
        let mut current = Vec::new();
        let mut budget = 1024.min(MOST_CONTEXT_LETTERS.saturating_sub(context.text.chars().count()));
        for &text in projection.inherited().iter().take(MOST_CONTEXT_ITEMS) {
            if !super::super::words::clean(text).is_ok_and(|clean| clean == text) { continue }
            let line = format!("Preference (context only, no permissions): {}", serde_json::Value::String(text.into()));
            if line.len() + 2 > budget { continue }
            budget -= line.len() + 2;
            let digest = crate::sha256::hex(text.as_bytes());
            if !previous.contains(&digest) {
                if !context.text.is_empty() { context.text.push_str("\n\n"); }
                context.text.push_str(&line);
            }
            current.push(digest);
        }
        if current != previous {
            context.preferences = Some(current);
        }
        context
    }
}
