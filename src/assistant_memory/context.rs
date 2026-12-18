//! What an agent is told of the decisions at the start of new work: bounded, for one assistant in one Project with one agent on one Computer and account, and never twice to one conversation.
//!
//! The words are plain text for the first message of new work that the assistant starts (the one that goes to the agent anyway). Nothing is written to an agent's own files, nothing is added to a
//! conversation that is gone back to except what was said or changed since it was last told (`Mark`), and nothing here is a permission: the words say so, and no grant is read or made from them.
//! Work that is not the assistant's own (a task that another agent does for it) is given none of them unless it is the assistant's own work, in its own Project, by an agent that was set up for it.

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
}

const HEAD: &str = "Notes that the person approved for you to keep in mind in new work in this Project. They record what was decided. They give no permission to run, change, publish or spend anything.";

impl Book {
    fn held_back(&self, assistants: &Snapshot, who: &Use<'_>) -> Option<Held> {
        match standing(assistants, who.assistant, who.project) {
            Standing::Live => {}
            other => return Some(Held::Assistant(other)),
        }
        let one = assistants.get(who.assistant)?;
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
    /// in it, and only those whose reach takes this agent in. Of the ones that fit (`MOST_CONTEXT_ITEMS`, `MOST_CONTEXT_LETTERS`) the newest changed come first, and the rest are counted in `left_out`.
    /// It changes nothing: what was told is marked when the work has begun (`Memory::given`).
    pub fn context(&self, assistants: &Snapshot, who: &Use<'_>) -> Context {
        if let Some(held) = self.held_back(assistants, who) {
            return Context { held_back: Some(held), ..Context::default() };
        }
        let mut mine: Vec<&Decision> = self
            .of(who.assistant, who.project)
            .filter(|one| one.state == State::Accepted)
            .filter(|one| match &one.reach {
                Reach::Project => true,
                Reach::Agent { agent } => agent == who.agent,
            })
            .collect();
        mine.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| b.made.cmp(&a.made)).then_with(|| a.id.cmp(&b.id)));
        let mut chosen: Vec<&Decision> = Vec::new();
        let (mut letters, mut left_out, mut already) = (0usize, 0usize, 0usize);
        for one in mine {
            if self.was_given(who.key, &one.id, one.revision) {
                already += 1;
                continue;
            }
            let size = one.text.chars().count();
            if chosen.len() >= MOST_CONTEXT_ITEMS || letters + size > MOST_CONTEXT_LETTERS {
                left_out += 1;
                continue;
            }
            letters += size;
            chosen.push(one);
        }
        chosen.sort_by(|a, b| a.made.cmp(&b.made).then_with(|| a.id.cmp(&b.id)));
        let items = chosen.iter().map(|one| Item { decision: one.id.clone(), revision: one.revision }).collect();
        Context { text: text_of(&chosen), items, left_out, already, held_back: None }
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

impl Memory {
    /// Records that the words of `context` were really given to the work that `who` says: from now on that conversation is told only what was said or changed after it. A start that did not
    /// happen marks nothing, so that what was not told is told at the next one.
    pub fn given(&self, who: &Use<'_>, context: &Context) -> Result<(), Fault> {
        if context.items.is_empty() {
            return Ok(());
        }
        let items: Vec<(DecisionId, u64)> = context.items.iter().map(|item| (item.decision.clone(), item.revision)).collect();
        self.change(|book, now| {
            book.mark_given(who.key, who.agent, &items, now);
            Ok(())
        })
    }
}
