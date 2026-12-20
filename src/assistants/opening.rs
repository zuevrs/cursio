//! What happens when a person opens an assistant: the one Thread that it has in a Project, begun or gone back to, and what is said where it cannot be.
//!
//! An assistant has one ordinary Thread in each Project it is allowed in, with the agent that it talks with. The first time a Thread is begun; after that the conversation that its binding names is gone
//! back to (the agent's own way of resuming one), also after the app was closed and opened again. Whether the agent still has that conversation is the agent's to say when it is asked to go back to it,
//! and the Thread says so in its own words: a conversation that the agent no longer has is not made up and not taken from another binding, and starting over is a step of its own (`start_over`) that
//! ends the tie and nothing else. Only the agent that it talks with is asked about: the agent that does its work is not looked at, started or counted when an assistant is only opened, so that a
//! simple question is one agent's one answer.

use super::Fault;
use super::agent::{Facts, Part};
use super::binding::Identity;
use super::boundary::Cleared;
use super::id::{AssistantId, BindingId};
use super::permit::{Ask, Refused};
use super::record::Seat;
use super::snapshot::Snapshot;
use super::store::Store;
use std::path::Path;

/// Why a new conversation begins where the assistant had none to go back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fresh {
    /// It was never opened in this Project.
    First,
    /// It was opened and the agent never said its conversation, so there is none to go back to.
    Unnamed,
}

/// What opening the assistant comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opening {
    /// A new conversation, with the agent that it talks with, in this folder.
    Begin { talks: Seat, cleared: Cleared, why: Fresh },
    /// Go back to the conversation that the binding names.
    Resume { talks: Seat, cleared: Cleared, binding: BindingId, conversation: String },
    /// It cannot be opened: the reason, and for an agent that cannot be used the one thing to do (`Refused::Agent`).
    Stopped(Refused),
}

impl Opening {
    /// The agent and model of the Thread that it would be, none where it cannot be opened. It is always the one it talks with.
    #[cfg(test)]
    pub fn seat(&self) -> Option<&Seat> {
        match self {
            Opening::Begin { talks, .. } | Opening::Resume { talks, .. } => Some(talks),
            Opening::Stopped(_) => None,
        }
    }
}

/// What opening the assistant `id` in `folder` of the Computer `host` comes to, from a read of the file and what is in hand about the agent now. Nothing is started, changed or asked of the agent here.
pub fn plan(snapshot: &Snapshot, id: &AssistantId, host: &str, folder: &Path, facts: &Facts) -> Opening {
    let Some(one) = snapshot.get(id) else { return Opening::Stopped(Refused::Assistant(Fault::Unknown(id.clone()))) };
    let who = Identity { host: host.to_string(), agent: one.seat_for(Part::Talks).agent.clone(), account: String::new() };
    let permit = match snapshot.permit(&Ask { assistant: id, part: Part::Talks, folder, who: &who, binding: None, facts }) {
        Ok(permit) => permit,
        Err(refused) => return Opening::Stopped(refused),
    };
    let (talks, cleared) = (permit.ready.key, permit.cleared.clone());
    let talks = Seat { agent: talks.to_string(), model: permit.ready.model.clone() };
    let Some(binding) = snapshot.binding_of(id, Part::Talks, &cleared.project) else {
        return Opening::Begin { talks, cleared, why: Fresh::First };
    };
    let Some(conversation) = binding.conversation.clone() else {
        return Opening::Begin { talks, cleared, why: Fresh::Unnamed };
    };
    // The binding is asked again as the use that it is for: who it was made for is who is in front (`binding_for_use` refuses another account, agent or Computer).
    let again = Ask { assistant: id, part: Part::Talks, folder, who: &binding.who, binding: Some(&binding.id), facts };
    if let Err(refused) = snapshot.permit(&again) {
        return Opening::Stopped(refused);
    }
    Opening::Resume { talks, cleared, binding: binding.id.clone(), conversation }
}

/// A person chose to start over where the conversation is lost: the tie to it ends, and the next opening begins a new one. The conversation itself is not touched (it is not Cursio's to
/// remove), and nothing of it is carried to the new one.
pub fn start_over(store: &Store, id: &AssistantId, binding: &BindingId) -> Result<(), Fault> {
    store.close_binding(id, binding)
}

/// Ties the Thread that an assistant was opened as to the assistant, once the agent has said its conversation: who the Thread ran as (`who`) and the conversation it named. The same Thread again
/// changes nothing. A Thread of another account than the one the assistant was bound to for here ends that binding and begins a new one with nothing of the old (`Snapshot::bind`).
pub fn remember(store: &Store, id: &AssistantId, cleared: &Cleared, who: &Identity, conversation: &str) -> Result<BindingId, Fault> {
    store.change(|snapshot, now| {
        let binding = snapshot.bind(id, Part::Talks, &cleared.project, who, now)?;
        snapshot.attach_conversation(id, &binding, conversation)?;
        Ok(binding)
    })
}

/// Only named conversations in Projects that are still allowed can be resumed outside a Project.
pub fn last_folder(one: &super::record::Assistant) -> Option<&Path> {
    one.bindings.iter().rev()
        .filter(|tie| tie.is_active() && tie.part == Part::Talks && tie.conversation.is_some())
        .find_map(|tie| one.allowed.iter().find(|place| place.project == tie.project))
        .map(|place| Path::new(&place.root))
}

/// New ties are appended. Keep a conversation opened again last too, without changing its identity or creation time.
pub fn visited(store: &Store, id: &AssistantId, binding: &BindingId) -> Result<(), Fault> {
    store.change(|snapshot, _| {
        let Some(one) = snapshot.assistants.iter_mut().find(|one| &one.id == id && one.is_active()) else { return Err(Fault::Unknown(id.clone())) };
        if let Some(at) = one.bindings.iter().position(|tie| &tie.id == binding && tie.is_active() && tie.part == Part::Talks) {
            let recent = one.bindings.remove(at);
            one.bindings.push(recent);
        }
        Ok(())
    })
}
