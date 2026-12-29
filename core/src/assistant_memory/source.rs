//! Where a decision came from, and whether the window may take a person back to it.
//!
//! The way back is the link of a Thread that the window already opens (`cursio://thread?agent=..&session=..&message=N`): the agent and the conversation, exactly, and never a name, so that a Thread
//! with the same name, or the newest one, is never opened in its place. What is asked here comes before that and only says whether to offer it: the conversation has to be one that this
//! assistant's own bindings have (or the Thread of a task that one of them handed out; a row of the history that is a task is the assistant's by its own record, `way_of`), on this Computer, and
//! not one of an account or an agent that the assistant was used under before. Where it is not, nothing is opened and the words say why. That the agent still HAS the session is the window's to find out when the link is pressed, and it says so when it has not.

use super::record::{Decision, Source};
use crate::assistants::binding::{Binding, Ended};
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Assistant;
use crate::assistants::snapshot::Snapshot;
use crate::chat_restart::fork_at::fingerprint;

/// What may be done with the place a decision came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// Nothing was kept of where the words came from: they were written for it.
    Nowhere,
    /// The Thread is one of this assistant's, on this Computer: it may be opened, by this agent and this conversation only, at this message where there is one.
    Open { agent: String, session: String, message: Option<u32> },
    /// The Thread is on another Computer than this one: nothing is opened here in its place.
    Elsewhere { host: String },
    /// The Thread is one of an account or an agent that the assistant was used under before: it is not opened as the one in use, and the reason is here.
    Earlier(Ended),
    /// The Thread is not one that this assistant has, or the assistant is gone: nothing is opened.
    NotYours,
}

/// What to do with the place of `decision`, as the assistants are now; `here` is the name of this Computer as the assistants say it (empty for the one that the window is on).
pub fn way(assistants: &Snapshot, decision: &Decision, here: &str) -> Way {
    let Some(source) = &decision.source else { return Way::Nowhere };
    match binding_of(assistants, &decision.owner, source, here) {
        Err(other) => other,
        Ok(binding) if binding.project != decision.project => Way::NotYours,
        Ok(binding) => opened(binding, source),
    }
}

/// The same for a place that is not a decision's but a row of the history's: it has to be a conversation or a task of `owner`, in whichever Project that assistant has it. A row that is a task is
/// the assistant's by the record of the task (`assistant_triggers::history` makes a Thread of it for no other), so a task that no binding lists is still its own: a binding keeps the newest
/// `MOST_TASKS` that it gave and no more, and a task whose start was refused after its binding ended was never listed.
pub fn way_of(assistants: &Snapshot, owner: &AssistantId, source: Option<&Source>, here: &str) -> Way {
    let Some(source) = source else { return Way::Nowhere };
    match binding_of(assistants, owner, source, here) {
        Ok(binding) => opened(binding, source),
        Err(Way::NotYours) if is_unlisted_task_of(assistants, owner, source) => Way::Open { agent: source.agent.clone(), session: source.thread.clone(), message: source.message },
        Err(other) => other,
    }
}

/// Whether `source` is a task that no binding of any assistant lists, and `owner` is an assistant that there is: a task that another assistant's binding lists is that one's, and is never taken for
/// `owner`'s.
fn is_unlisted_task_of(assistants: &Snapshot, owner: &AssistantId, source: &Source) -> bool {
    let Some(task) = source.task.as_deref() else { return false };
    if assistants.get(owner).is_none() || task.trim().is_empty() || source.thread.trim().is_empty() {
        return false;
    }
    !assistants.all().iter().flat_map(|one| &one.bindings)
        .any(|binding| binding.tasks.iter().any(|given| given.id == task))
        && !claimed_session(assistants, source)
}

// A legacy task without a native id and an evicted history row can
// point to an unlisted child, never to an already identified session.
fn claimed_session(assistants: &Snapshot, source: &Source) -> bool {
    assistants.all().iter().flat_map(|one| &one.bindings).any(|binding| {
        binding.who.host == source.host && binding.who.agent == source.agent
            && (binding.conversation.as_deref() == Some(source.thread.as_str())
                || binding.tasks.iter().any(|given| given.native.as_ref() == Some(&source.thread)))
    })
}

/// The binding of `owner` that has the conversation (or the task) of `source`, or the way that says why none does.
fn binding_of<'a>(assistants: &'a Snapshot, owner: &AssistantId, source: &Source, here: &str) -> Result<&'a Binding, Way> {
    if assistants.get(owner).is_none() {
        return Err(Way::NotYours);
    }
    if source.host != here {
        return Err(Way::Elsewhere { host: source.host.clone() });
    }
    // A task id alone cannot authorize an arbitrary deep link. The
    // executor records the native child session when the task starts.
    if source.thread.trim().is_empty() {
        return Err(Way::NotYours);
    }
    let found = match &source.task {
        Some(task) => owner_of_task(assistants, task).filter(|(_, binding)| {
            binding.who.host == source.host && binding.who.agent == source.agent
                && binding.tasks.iter().any(|given| given.id == *task
                    && given.native.as_ref().map_or_else(|| !claimed_session(assistants, source), |native| native == &source.thread))
        }),
        None => owner_of_conversation(assistants, &source.host, &source.agent, &source.thread),
    };
    match found {
        Some((assistant, binding)) if &assistant.id == owner
            && super::scope::current_root(assistant, &binding.project) => Ok(binding),
        _ => Err(Way::NotYours),
    }
}

/// What a binding of the right owner allows: a conversation of an account or an agent that the assistant was used under before is not opened as the one in use.
fn opened(binding: &Binding, source: &Source) -> Way {
    if let Some(retired) = binding.retired
        && matches!(retired.why, Ended::Replaced | Ended::AccountGone | Ended::AgentChanged)
    {
        return Way::Earlier(retired.why);
    }
    Way::Open { agent: source.agent.clone(), session: source.thread.clone(), message: source.message }
}

/// The assistant and the binding that have the conversation `conversation` of `agent` on the Computer `host`, one that ended too.
pub(super) fn owner_of_conversation<'a>(assistants: &'a Snapshot, host: &str, agent: &str, conversation: &str) -> Option<(&'a Assistant, &'a Binding)> {
    let mut claims = assistants.all().iter().flat_map(|one| {
        one.bindings.iter().filter(move |have| have.who.host == host && have.who.agent == agent
            && have.conversation.as_deref() == Some(conversation)).map(move |have| (one, have))
    });
    let first = claims.next()?;
    claims.next().is_none().then_some(first)
}

/// The assistant and the binding that the task `task` was given in, one that ended too.
fn owner_of_task<'a>(assistants: &'a Snapshot, task: &str) -> Option<(&'a Assistant, &'a Binding)> {
    let mut claims = assistants.all().iter().flat_map(|one| {
        one.bindings.iter().flat_map(move |have| have.tasks.iter()
            .filter(move |given| given.id == task).map(move |_| (one, have)))
    });
    let first = claims.next()?;
    claims.next().is_none().then_some(first)
}

// Keep the immutable turn separate from editable words and the display title.
// The extension map round-trips through old readers and through edit/undo.
pub(super) const TURN: &str = "reply_fingerprints";

// Undo history is bounded. Keep the original side and comparison key even
// after the oldest wording is gone, without keeping another copy of the text.
const ORIGINAL_KEY: &str = "turn_wording_hash";
const USER_MESSAGE: &str = "turn_user_message";

pub fn user_source(one: &Decision) -> bool {
    let Ok(Some((prompt, _))) = fingerprints(one) else { return false };
    if let Some(side) = one.other.get(USER_MESSAGE) {
        return side.as_bool() == Some(true);
    }
    // Legacy decisions predate the explicit side.
    let original = one.before.last().map_or(one.text.as_str(), |old| old.text.as_str());
    fingerprint(original) == prompt
}

/// The chooser and the locked write must agree, including after another
/// window corrects a suggestion while this window still shows its old words.
pub fn recorded(book: &super::book::Book, owner: &AssistantId, project: &ProjectId, text: &str) -> Option<u64> {
    // A later capture batch should agree with the in-batch and dismissal checks.
    // Keep the original fingerprint format for records written by older versions.
    let key = super::journal::normalized(text);
    let digest = fingerprint(&super::words::key(text));
    book.of(owner, project).find(|one| {
        super::journal::normalized(&one.text) == key || (one.source.is_some() && (
            one.other.get(ORIGINAL_KEY).and_then(serde_json::Value::as_str) == Some(digest.as_str())
                || one.before.iter().any(|old| super::journal::normalized(&old.text) == key)
        ))
    }).map(|one| one.revision)
}

pub fn save_reply(
    book: &mut super::book::Book,
    at: &super::scope::Anchor,
    words: &str,
    from: Source,
    now: u64,
    prompt: &str,
    reply: &str,
) -> Result<super::id::DecisionId, super::Fault> {
    record_reply(book, at, words, from, now, prompt, reply, false)
}

pub fn propose_reply(
    book: &mut super::book::Book,
    at: &super::scope::Anchor,
    words: &str,
    from: Source,
    now: u64,
    prompt: &str,
    reply: &str,
) -> Result<super::id::DecisionId, super::Fault> {
    // A person adding a pending item must never evict another pending item.
    if book.of(at.assistant(), at.project()).filter(|one| one.state == super::record::State::Proposed).count() >= super::MOST_PROPOSED {
        return Err(super::Fault::Full { what: "proposals", most: super::MOST_PROPOSED });
    }
    record_reply(book, at, words, from, now, prompt, reply, true)
}

fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn record_reply(
    book: &mut super::book::Book,
    at: &super::scope::Anchor,
    words: &str,
    from: Source,
    now: u64,
    prompt: &str,
    reply: &str,
    pending: bool,
) -> Result<super::id::DecisionId, super::Fault> {
    if from.task.is_some() || from.message.is_none() || !valid_hash(prompt) || !valid_hash(reply) {
        return Err(super::Fault::Scope("the original turn is unavailable"));
    }
    // A concurrent save must not attach this turn to a different decision.
    let text = super::words::clean(words)?;
    if let Some(revision) = recorded(book, at.assistant(), at.project(), &text) {
        return Err(super::Fault::Stale { revision });
    }
    let id = if pending {
        book.put_forward(at, words, Some(from), now)?
    } else {
        book.save(at, words, Some(from), now)?
    };
    let one = book.decisions.iter_mut().find(|one| one.id == id).ok_or(super::Fault::NoId)?;
    one.other.insert(TURN.into(), serde_json::Value::String(format!("{prompt}{reply}")));
    one.other.insert(ORIGINAL_KEY.into(), serde_json::Value::String(fingerprint(&super::words::key(&text))));
    one.other.insert(USER_MESSAGE.into(), serde_json::Value::Bool(fingerprint(&text) == prompt));
    Ok(id)
}

/// Missing means a legacy link. A damaged fingerprint must never downgrade to
/// a positional jump.
pub fn fingerprints(one: &Decision) -> Result<Option<(&str, &str)>, ()> {
    match (one.other.get(ORIGINAL_KEY), one.other.get(USER_MESSAGE)) {
        (None, None) => {}
        (Some(key), Some(side)) if side.is_boolean() && key.as_str().is_some_and(valid_hash) && one.other.contains_key(TURN) => {}
        _ => return Err(()),
    }
    let Some(value) = one.other.get(TURN) else { return Ok(None) };
    let pair = value.as_str().ok_or(())?;
    if pair.len() != 128 || !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(());
    }
    Ok(Some(pair.split_at(64)))
}
