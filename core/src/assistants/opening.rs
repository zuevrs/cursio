//! What happens when a person opens an assistant: the selected Thread in a Project, begun or gone back to, and what is said where it cannot be.
//!
//! An assistant can have several Threads in each Project it is allowed in, with the agent that it talks with. The first time a Thread is begun; after that the conversation that its binding names is gone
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

pub fn readable(snapshot: &Snapshot) -> bool {
    use super::file::Found;
    matches!(snapshot.found(), Found::Read | Found::Nothing) && snapshot.unread().is_empty()
}

/// Retire named local ties even for archived bots and explicitly closed chats.
/// A reused profile name must never revive the previous login's conversations.
pub fn removed_profile(store: &Store, agent: &str, profile: &str) -> Result<(), Fault> {
    if profile.is_empty() || agent.is_empty() {
        return Err(Fault::Scope("missing account identity"));
    }
    let before = store.inspect();
    if readable(&before) && !before.all().iter().flat_map(|one| &one.bindings).any(|tie| {
        tie.who.host.is_empty() && tie.who.agent == agent && tie.who.account == profile
    }) {
        return Ok(());
    }
    store.change(|snapshot, now| {
        if !readable(snapshot) {
            return Err(Fault::Unreadable("assistant records are temporarily unavailable".into()));
        }
        snapshot.end_account("", agent, profile, now);
        Ok(())
    })
}

/// Only a complete read can confirm removal. In particular a missing mount,
/// a quarantined document or an unread row is not a request to start over.
pub fn missing_owner(snapshot: &Snapshot, id: &AssistantId) -> Fault {
    use super::file::Found;
    if let Some(reason) = snapshot.found().forbids_writing() {
        return reason;
    }
    if matches!(snapshot.found(), Found::Read) && readable(snapshot) {
        return Fault::Unknown(id.clone());
    }
    Fault::Unreadable("assistant records are temporarily unavailable".into())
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
    #[cfg(any(test, test_support))]
    pub fn seat(&self) -> Option<&Seat> {
        match self {
            Opening::Begin { talks, .. } | Opening::Resume { talks, .. } => Some(talks),
            Opening::Stopped(_) => None,
        }
    }
}

/// What opening the assistant `id` in `folder` of the Computer `host` comes to, from a read of the file and what is in hand about the agent now. Nothing is started, changed or asked of the agent here.
pub fn plan(snapshot: &Snapshot, id: &AssistantId, host: &str, folder: &Path, facts: &Facts) -> Opening {
    plan_for(snapshot, id, host, "", folder, facts)
}

/// A caller with a named account must supply it independently of the stored binding.
pub fn plan_for(snapshot: &Snapshot, id: &AssistantId, host: &str, account: &str, folder: &Path, facts: &Facts) -> Opening {
    let Some(one) = snapshot.get(id).filter(|_| readable(snapshot)) else {
        return Opening::Stopped(Refused::Assistant(missing_owner(snapshot, id)));
    };
    let who = Identity { host: host.to_string(), agent: one.seat_for(Part::Talks).agent.clone(), account: account.to_string() };
    let permit = match snapshot.permit(&Ask { assistant: id, part: Part::Talks, folder, who: &who, binding: None, facts }) {
        Ok(permit) => permit,
        Err(refused) => return Opening::Stopped(refused),
    };
    let (talks, cleared) = (permit.ready.key, permit.cleared.clone());
    let talks = Seat { agent: talks.to_string(), model: permit.ready.model.clone() };
    let Some(binding) = snapshot.binding_of(id, Part::Talks, &cleared.project) else {
        return Opening::Begin { talks, cleared, why: Fresh::First };
    };
    if binding.who != who || binding.who.agent != talks.agent {
        return Opening::Stopped(Refused::Binding(Fault::Scope("the conversation is for another seat")));
    }
    let Some(conversation) = binding.conversation.clone() else {
        return Opening::Begin { talks, cleared, why: Fresh::Unnamed };
    };
    if snapshot.sole_holder_of(&conversation).is_none_or(|(owner, tie)| owner.id != *id || tie.id != binding.id) {
        return Opening::Stopped(Refused::Binding(Fault::NoBinding(binding.id.clone())));
    }
    let again = Ask { assistant: id, part: Part::Talks, folder, who: &who, binding: Some(&binding.id), facts };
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
    save_session(store, id, cleared, who, conversation, None)
}

/// A second chat is created only after its agent reports a distinct session.
/// Retrying the same report reuses its binding without changing the selection.
pub fn save_session(store: &Store, id: &AssistantId, cleared: &Cleared, who: &Identity, conversation: &str, parent: Option<&BindingId>) -> Result<BindingId, Fault> {
    store.change(|snapshot, now| {
        if !readable(snapshot) {
            return Err(Fault::Unreadable("assistant records are temporarily unavailable".into()));
        }
        let current = snapshot.clear(id, &who.host, &cleared.folder).map_err(|_| Fault::Scope("the folder is unavailable"))?;
        if &current != cleared {
            return Err(Fault::Scope("the Project has changed"));
        }
        if let Some(source) = parent {
            let original = snapshot.binding_for_use(id, source, who, &cleared.project)?;
            if original.part != Part::Talks || original.conversation.is_none() {
                return Err(Fault::Scope("the source is not a named chat"));
            }
        }
        if let Some((owner, tie)) = snapshot.owner_of_conversation(&who.host, &who.agent, conversation) {
            if &owner.id != id || tie.part != Part::Talks || tie.holds_for(who, &cleared.project).is_err()
                || parent == Some(&tie.id) || owner.seat_for(Part::Talks).agent != who.agent
                || snapshot.sole_holder_of(conversation).is_none_or(|(_, held)| held.id != tie.id)
            {
                return Err(Fault::Scope("that conversation belongs to another binding"));
            }
            return Ok(tie.id.clone());
        }
        // Repeat the pane's ownership check inside the write lock. Two agents
        // may have reported the same id since the window last read the store.
        if snapshot.live_bindings().any(|(_, tie)| tie.conversation.as_deref() == Some(conversation)) {
            return Err(Fault::Scope("that conversation belongs to another binding"));
        }
        let binding = match parent {
            Some(source) => snapshot.sibling(id, source, &cleared.project, who, now)?,
            None => snapshot.bind(id, Part::Talks, &cleared.project, who, now)?,
        };
        snapshot.attach_conversation(id, &binding, conversation)?;
        Ok(binding)
    })
}

/// A picked provider cannot claim a pre-existing session, including a
/// retired one, or acquire a different parent while starting up.
pub fn save_side(store: &Store, choice: &super::permit::SideThread, cleared: &Cleared,
    who: &Identity, session: &str) -> Result<BindingId, Fault>
{
    store.change(|snapshot, now| {
        let id = &choice.owner;
        let one = snapshot.get(id).ok_or_else(|| missing_owner(snapshot, id))?;
        let source = one.bindings.iter().find(|tie| tie.id == choice.parent.id);
        if !choice.current(one, cleared) || who.agent != choice.seat.agent || !who.account.is_empty() || !who.host.is_empty()
            || one.check_use("", &cleared.folder).as_ref() != Ok(cleared)
            || !source.is_some_and(|tie| super::reopen::eligible(snapshot, id, tie))
            || snapshot.all().iter().flat_map(|owner| &owner.bindings).any(|tie| tie.conversation.as_deref() == Some(session))
        {
            return Err(Fault::Scope("the Thread or its parent has changed"));
        }
        snapshot.attach_side(choice, session, now)
    })
}

/// Only named conversations in Projects that are still allowed can be resumed outside a Project.
pub fn last_folder(one: &super::record::Assistant) -> Option<&Path> {
    if !one.is_active() { return None }
    one.bindings.iter().rev()
        .filter(|tie| tie.is_active() && tie.part == Part::Talks && tie.conversation.is_some() && tie.who.host == one.host && tie.who.agent == one.talks.agent)
        .find_map(|tie| one.allowed.iter().find(|place| place.project == tie.project))
        .map(|place| Path::new(&place.root))
}

/// New ties are appended. Keep a conversation opened again last too, without changing its identity or creation time.
pub fn visited(store: &Store, id: &AssistantId, binding: &BindingId) -> Result<(), Fault> {
    store.change(|snapshot, _| {
        let index = snapshot.all().iter().position(|one| &one.id == id && one.is_active()).ok_or_else(|| Fault::Unknown(id.clone()))?;
        let one = &snapshot.assistants[index];
        let at = one.bindings.iter().position(|tie| &tie.id == binding && tie.is_active() && tie.part == Part::Talks
            && tie.who.host == one.host && one.thread_seat(tie).is_some()
            && one.bound_folder(&tie.project).is_some()).ok_or_else(|| Fault::NoBinding(binding.clone()))?;
        let tie = &one.bindings[at];
        let holder = tie.conversation.as_deref().and_then(|session| snapshot.sole_holder_of(session));
        if holder.is_none_or(|(owner, held)| &owner.id != id || held != tie) {
            return Err(Fault::NoBinding(binding.clone()));
        }
        let one = &mut snapshot.assistants[index];
        if at + 1 == one.bindings.len() {
            return Ok(());
        }
        let recent = one.bindings.remove(at);
        one.bindings.push(recent);
        Ok(())
    })
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use crate::assistants::file::Found;
    use crate::assistants::fixtures::{personal, place, store_at};

    #[test]
    fn only_a_complete_reload_can_report_a_removed_assistant() {
        let path = place("owner-read");
        let store = store_at(&path);
        let id = store.create(personal("Mira")).unwrap();
        let mut interrupted = store.read();
        interrupted.assistants.clear();
        for found in [Found::Nothing, Found::Held("busy".into()), Found::Newer(999), Found::SetAside(path.clone())] {
            interrupted.found = found;
            assert!(matches!(missing_owner(&interrupted, &id), Fault::Unreadable(_) | Fault::Newer(_)));
        }
        interrupted.found = Found::Read;
        interrupted.unread.push(serde_json::Value::Null);
        assert!(matches!(missing_owner(&interrupted, &id), Fault::Unreadable(_)));
        let recovered = store_at(&path).read();
        assert!(recovered.get(&id).is_some());
        store.archive(&id, recovered.get(&id).unwrap().revision).unwrap();
        let archived = store.read();
        assert!(!archived.get(&id).unwrap().is_active());
        store.let_go(&id, archived.get(&id).unwrap().revision).unwrap();
        assert!(matches!(missing_owner(&store.read(), &id), Fault::Unknown(gone) if gone == id));
    }
}
