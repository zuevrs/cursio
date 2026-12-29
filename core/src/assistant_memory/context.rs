//! What an agent is told of the decisions at the start of new work: bounded, for one assistant in one Project with one agent on one Computer and account, and never twice to one conversation.
//!
//! The words are plain text for the first message of new work that the assistant starts (the one that goes to the agent anyway). Nothing is written to an agent's own files, nothing is added to a
//! conversation that is gone back to except what was said or changed since it was last told (`Mark`), and nothing here is a permission: the words say so, and no grant is read or made from them.
//! Work that is not the assistant's own (a task that another agent does for it) is given none of them unless it is the assistant's own work, in its own Project, by an agent that was set up for it.

mod delivery;
mod thread;
pub use thread::live_thread;
use thread::Receipts;
pub mod topics;
#[cfg(test)]
mod topic_isolation;
#[cfg(test)]
mod recovery;

use super::Fault;
use super::book::Book;
use super::id::DecisionId;
use super::record::{Decision, Reach, State};
use super::scope::{Standing, standing};
use super::store::Memory;
use super::{MOST_CONTEXT_ITEMS, MOST_CONTEXT_LETTERS};
use crate::assistants::binding::{Identity, Mismatch};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::snapshot::Snapshot;

/// Dispatch identity, separate from the batch of memory still to be told.
/// The role and the local instructions can change independently.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadProfile {
    pub recipient: String,
    pub binding: Option<String>,
    pub generation: u64,
    pub role: String,
    pub rules: String,
    pub revision: String,
}

/// What the words are for.
#[derive(Clone, Copy, Debug)]
pub struct Use<'a> {
    pub assistant: &'a AssistantId,
    pub project: &'a ProjectId,
    /// The Computer the work runs on (empty for this one), the agent that does it by the key of its card, and the account that agent is signed in as.
    pub host: &'a str,
    pub agent: &'a str,
    pub account: &'a str,
    /// What the words are given to: the binding of a conversation, or a task. A decision that was given to a key, as it was worded then, is not given to it again.
    pub key: &'a str,
    /// The binding that the conversation is of, where it is one: it is asked again that it is in use and was made for exactly this agent and account.
    pub binding: Option<&'a BindingId>,
}

/// Why nothing is given where nothing may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// The assistant is gone, put away, or not allowed in the Project.
    Assistant(Standing),
    /// The work is on another Computer than the assistant's.
    Computer,
    /// The agent is not one that was set up for the assistant.
    Agent,
    /// The conversation is of another account, another agent or another Project, or has ended.
    Binding(Mismatch),
    /// The assistant has no such conversation.
    NoBinding,
}

impl Held {
    pub fn words(self) -> String {
        match self {
            Held::Assistant(standing) => standing.words().to_string(),
            Held::Computer => "the work is on another Computer than the assistant's".to_string(),
            Held::Agent => "that agent is not the one that was set up for the assistant".to_string(),
            Held::Binding(mismatch) => mismatch.to_string(),
            Held::NoBinding => "the assistant has no such conversation".to_string(),
        }
    }
}

/// A decision as it was worded when it went into the words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub decision: DecisionId,
    pub revision: u64,
}

/// Whose work the words were made for: everything of `Use` but the conversation or task that they are given to, which is not known until the work has begun.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    assistant: AssistantId,
    project: ProjectId,
    host: String,
    agent: String,
    account: String,
    binding: Option<BindingId>,
}

impl Owner {
    fn of(who: &Use<'_>) -> Owner {
        Owner {
            assistant: who.assistant.clone(),
            project: who.project.clone(),
            host: who.host.to_string(),
            agent: who.agent.to_string(),
            account: who.account.to_string(),
            binding: who.binding.cloned(),
        }
    }
}

/// What would be told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// The words to put in front of the first message, empty where there is nothing to tell.
    pub text: String,
    /// What the words are made of, to be marked (`Memory::given`) once the work has really begun, and not before.
    pub items: Vec<Item>,
    /// How many decisions of this work were left out because there are more than fit.
    pub left_out: usize,
    /// How many were given to this conversation or task already, in the very words they have now.
    pub already: usize,
    /// Why nothing is given, where nothing may be.
    pub held_back: Option<Held>,
    /// Whose work the words were made for, so that they are marked as given to no other work (`Memory::given`).
    owner: Option<Owner>,
    active: Option<(String, String)>,
    preferences: Option<Vec<String>>,
    /// The binding's compaction generation and last acknowledged batch.
    pub generation: u64,
    sequence: u64,
}

const HEAD: &str = "Notes that the person approved for you to keep in mind in this Project. Context only. They give no permission to run, change, publish or spend anything.";

impl Book {
    fn held_back(&self, assistants: &Snapshot, who: &Use<'_>) -> Option<Held> {
        match standing(assistants, who.assistant, who.project) {
            Standing::Live => {}
            other => return Some(Held::Assistant(other)),
        }
        let Some(one) = assistants.get(who.assistant) else { return Some(Held::NoBinding) };
        if one.host != who.host {
            return Some(Held::Computer);
        }
        let set_up = one.talks.agent == who.agent || one.works.as_ref().is_some_and(|works| works.agent == who.agent);
        if !set_up {
            return Some(Held::Agent);
        }
        if let Some(binding) = who.binding {
            let identity = Identity { host: who.host.to_string(), agent: who.agent.to_string(), account: who.account.to_string() };
            match assistants.binding_for_use(who.assistant, binding, &identity, who.project) {
                Ok(_) => {}
                Err(crate::assistants::Fault::Binding(mismatch)) => return Some(Held::Binding(mismatch)),
                Err(_) => return Some(Held::NoBinding),
            }
        }
        None
    }

    /// What the decisions of `who.assistant` in `who.project` come to as words for the work that `who` says, looked at against the assistants as they are NOW. Only decisions that were said yes to are
    /// in it, and only those whose reach takes this agent in. Of the ones that fit (`MOST_CONTEXT_ITEMS`, `MOST_CONTEXT_LETTERS`) the rules come first, since a rule that a person marked as one is what must be kept
    /// and is never what a newer note pushed out, then current notes from sibling conversations and recent decisions; the rest are counted in `left_out`.
    /// It changes nothing: what was told is marked when the work has begun (`Memory::given`). What was chosen for one work is not what starts another: a start asks for the words again from the
    /// assistants and the decisions as they are by then, and what it sends is what that gives, so that nothing taken back or moved to other work in between is still told.
    pub fn context(&self, assistants: &Snapshot, who: &Use<'_>) -> Context {
        if let Some(held) = self.held_back(assistants, who) {
            return Context { held_back: Some(held), ..Context::default() };
        }
        if self.found().forbids_writing().is_some() {
            return Context::default();
        }
        let mine: Vec<&Decision> = self
            .of(who.assistant, who.project)
            .filter(|one| one.state == State::Accepted)
            // Loaded rows can predate validation at write time. Do not repair
            // or truncate approved content on its way to the agent.
            .filter(|one| super::words::clean(&one.text).is_ok_and(|clean| clean == one.text))
            .filter(|one| match &one.reach {
                Reach::Project => true,
                Reach::Agent { agent } => agent == who.agent,
            })
            .collect();
        // A source is only a ranking hint after approval and scope checks.
        // Match a live sibling by identity, never by title or a raw task link.
        let identity = Identity { host: who.host.into(), agent: who.agent.into(), account: who.account.into() };
        let mut siblings = std::collections::HashSet::new();
        for binding in assistants.get(who.assistant).into_iter().flat_map(|one| &one.bindings) {
            let Some(thread) = binding.conversation.as_deref() else { continue };
            if Some(&binding.id) != who.binding && binding.holds_for(&identity, who.project).is_ok()
                && super::source::owner_of_conversation(assistants, who.host, who.agent, thread).is_some()
            {
                siblings.insert(thread);
            }
        }
        let now = crate::manager_notes::now();
        // An alias must never consult a sibling conversation's receipts.
        let key = who.binding.map_or(who.key, BindingId::as_str);
        let receipts = Receipts::read(self, who.binding);
        let rows = mine.iter().enumerate().map(|(index, one)| {
            let related = one.source.as_ref().is_some_and(|source| {
                source.task.is_none() && source.host == who.host && source.agent == who.agent
                    && siblings.contains(source.thread.as_str())
            });
            let reviewed = one.other.get("reviewed_at").and_then(|value| value.as_u64()).unwrap_or_default();
            // A future timestamp from an imported row cannot reserve a slot.
            let changed = one.changed.max(one.made);
            let activity = [changed, reviewed].into_iter().filter(|at| *at <= now).max().unwrap_or_default();
            delivery::Candidate {
                index,
                text: &one.text,
                required: one.required,
                current: changed <= now && reviewed <= now && !self.review(one, now).due,
                related,
                recent: activity,
                changed,
                made: one.made,
                id: &one.id,
                sent: !key.is_empty() && receipts.given(self, key, &one.id, one.revision),
            }
        });
        let delivery::Delivery { selected, already, left_out } =
            delivery::choose(rows.collect(), MOST_CONTEXT_ITEMS, MOST_CONTEXT_LETTERS.saturating_sub(HEAD.chars().count()));
        let mut chosen: Vec<&Decision> = selected.into_iter().map(|index| mine[index]).collect();
        chosen.sort_by(|a, b| a.made.cmp(&b.made).then_with(|| a.id.cmp(&b.id)));
        let items = chosen.iter().map(|one| Item { decision: one.id.clone(), revision: one.revision }).collect();
        Context { text: text_of(&chosen), items, left_out, already, owner: Some(Owner::of(who)),
            generation: receipts.generation, sequence: receipts.sequence, ..Context::default() }
    }
}

/// The words that are put in front of the work: a line that says what they are, and each decision as an item, a line that goes on being indented under it.
fn text_of(chosen: &[&Decision]) -> String {
    if chosen.is_empty() {
        return String::new();
    }
    let mut out = String::from(HEAD);
    for one in chosen {
        let mut lines = one.text.lines();
        out.push_str("\n- ");
        out.push_str(lines.next().unwrap_or(""));
        for line in lines {
            out.push_str("\n  ");
            out.push_str(line);
        }
    }
    out
}

impl Context {
    pub fn has_delivery(&self) -> bool {
        !self.items.is_empty() || self.active.is_some() || self.preferences.is_some()
    }

    /// The actual batch, independent of changes to unrelated Projects or file clocks.
    pub fn delivery_revision(&self) -> String {
        let items: Vec<_> = self.items.iter().map(|item| (&item.decision, item.revision)).collect();
        crate::sha256::hex(serde_json::json!([items, self.active, self.preferences, self.text]).to_string().as_bytes())
    }
}

impl Book {
    pub fn with_work(&self, assistants: &Snapshot, who: &Use<'_>, tasks: &crate::assistant_tasks::book::Book) -> Context {
        let mut context = self.context(assistants, who);
        let Some(binding) = who.binding else { return context };
        if context.owner.is_none() || binding.as_str() != who.key { return context; }
        let Some(work) = thread::work(assistants, who, tasks, MOST_CONTEXT_ITEMS.saturating_sub(context.items.len())) else { return context };
        let receipt = thread::work_key(who, binding);
        let previous = self.other.get(&receipt).and_then(|v| v.as_str());
        if previous == Some(&work.key) || previous.is_none() && work.empty
            || context.text.chars().count() + 2 + work.text.chars().count() > MOST_CONTEXT_LETTERS
        {
            return context;
        }
        if !context.text.is_empty() { context.text.push_str("\n\n"); }
        context.text.push_str(&work.text);
        context.active = Some((receipt, work.key));
        context
    }
}

impl Memory {
    /// Records that the words of `context` were really given to the work that `who` says: from now on that conversation is told only what was said or changed after it. A start that did not
    /// happen marks nothing, so that what was not told is told at the next one. Words that were made for other work (another helper, Project, Computer, agent, account or conversation than
    /// `who` says) are refused and mark nothing: they are not what that work was told, and they are made again for it. A decision that was removed since the words were made is not marked either, so that no mark outlives it.
    pub fn given(&self, who: &Use<'_>, context: &Context) -> Result<(), Fault> {
        if !context.has_delivery() {
            return Ok(());
        }
        let Some(key) = delivery::receipt_key(who.binding.map(BindingId::as_str), who.key) else {
            return Err(Fault::Scope("a conversation or task is needed to record delivery"));
        };
        let mut recipient = Owner::of(who);
        // The first successful send can establish a binding. Only this
        // transition, to the actual id used as the delivery key, is allowed.
        if context.owner.as_ref().is_some_and(|owner| owner.binding.is_none())
            && who.binding.is_some()
        {
            recipient.binding = None;
        }
        if context.owner.as_ref() != Some(&recipient) {
            return Err(Fault::Scope("the words were made for other work than the work that began: make them again for it"));
        }
        let items: Vec<(DecisionId, u64)> = context.items.iter().map(|item| (item.decision.clone(), item.revision)).collect();
        self.change(|book, now| {
            let mut receipts = Receipts::read(book, who.binding);
            if context.generation != receipts.generation {
                return Err(Fault::Scope("the conversation has advanced since this delivery"));
            }
            if context.sequence != receipts.sequence { return Ok(()) }
            // A late receipt must never displace a newer revision or consume
            // mark capacity on behalf of an edited or withdrawn decision.
            let still_there: Vec<_> = items.into_iter().filter(|(id, revision)| {
                let current = book.get(id)
                    .filter(|one| one.is_accepted() && &one.owner == who.assistant && &one.project == who.project)
                    .map(|one| one.revision);
                delivery::pending(*revision, current, receipts.given(book, key, id, *revision))
            }).collect();
            book.mark_given(key, who.agent, &still_there, now);
            if let Some(binding) = who.binding {
                if receipts.generation != 0 {
                    receipts.notes.retain(|id, _| book.all().iter().any(|row| row.id.as_str() == id && row.is_accepted()));
                    for (id, revision) in &still_there {
                        receipts.notes.insert(id.as_str().to_owned(), *revision);
                    }
                }
                if let Some(preferences) = &context.preferences {
                    receipts.preferences.clone_from(preferences);
                }
                receipts.sequence = receipts.sequence.checked_add(1).ok_or(Fault::TooBig)?;
                receipts.save(book, binding);
            }
            if let Some((receipt, digest)) = &context.active
                && book.other.get(receipt).and_then(|v| v.as_str()) != Some(digest)
            {
                book.other.insert(receipt.clone(), digest.clone().into());
                book.dirty = true;
            }
            Ok(())
        })
    }
}
