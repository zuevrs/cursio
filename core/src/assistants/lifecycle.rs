//! What a person does with an assistant after making it: changes what it is set up with, puts it away, brings it back, and lets go of one that was put away.
//!
//! - A form (`Edit`) changes the role and the agents and models. It is made from a view of the assistant (its `revision`) and is refused when the assistant has been changed since
//!   (`Fault::Stale`), so that a form that sat open never takes away what another window did. A form that says what is already so changes nothing and moves no revision.
//! - Changing the agent of a part (the one it talks with, or the one that works) ends the bindings of that part (`Ended::AgentChanged`): a conversation of one agent is never carried to another.
//!   Changing only the model keeps them: a model is not who a conversation is for. The Computer of an assistant is not edited: it is where its Projects are, so another Computer is another assistant.
//! - Putting an assistant away (`archive`) keeps it whole, bindings and all, and takes it out of every list, mention and use. It keeps no name from the others while it is away, and a name that was
//!   taken meanwhile is not taken back: `restore` says so, and takes another name for it where it is asked to.
//! - `let_go` removes an assistant that was put away, and with it the ties that it held. What was said in its conversations and the files of the agents are not Cursio's to remove here and are not
//!   touched: nothing in this module opens, lists or deletes a session. Letting go is how room is made when there are as many as are kept (`MOST_ASSISTANTS`).

use super::agent::Part;
use super::binding::Ended;
use super::id::AssistantId;
use super::names;
use super::record::Seat;
use super::snapshot::{Snapshot, seat};
use super::Fault;

/// What a person changed in the form of an assistant. What is `None` stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    pub role: Option<String>,
    pub talks: Option<Seat>,
    /// `Some(None)` takes the other agent away: the one it talks with does its work too.
    pub works: Option<Option<Seat>>,
}

impl super::record::Assistant {
    /// Background reviews also honor older records that explicitly vetoed a scan.
    pub fn allows_background(&self) -> bool {
        self.is_active() && self.other.get("paused").is_none_or(|flag| flag.as_bool() == Some(false))
            && !crate::assistant_availability::paused(self.id.as_str())
    }
}

impl Snapshot {
    /// Changes the assistant `id`, as the caller saw it at revision `seen`, as `edit` says. Nothing changes when anything of the form is refused, when the assistant is archived or when it was changed
    /// since `seen`. The bindings of a part whose agent is another now end (`Ended::AgentChanged`).
    pub fn edit(&mut self, id: &AssistantId, edit: Edit, seen: u64, now: u64) -> Result<(), Fault> {
        let Edit { role, talks, works } = edit;
        let role = role.map(|role| names::line(&role, "role", true)).transpose()?;
        let talks = talks.map(|talks| seat(talks, "agent it talks with")).transpose()?;
        let works = works.map(|works| works.map(|works| seat(works, "agent it works with")).transpose()).transpose()?;
        let one = self.open_for_change(id, seen)?;
        let agents = [Part::Talks, Part::Works].map(|part| one.seat_for(part).agent.clone());
        let before = (one.role.clone(), one.talks.clone(), one.works.clone());
        if let Some(role) = role {
            one.role = role;
        }
        if let Some(talks) = talks {
            one.talks = talks;
        }
        if let Some(works) = works {
            one.works = works;
        }
        if before == (one.role.clone(), one.talks.clone(), one.works.clone()) {
            return Ok(());
        }
        one.revision += 1;
        one.changed = now;
        for (part, was) in [Part::Talks, Part::Works].into_iter().zip(agents) {
            if one.seat_for(part).agent != was {
                one.end_bindings_of(part, Ended::AgentChanged, now);
            }
        }
        Ok(())
    }

    /// Puts the assistant `id`, as the caller saw it at revision `seen`, away. It is kept as it is, with its bindings.
    pub fn archive(&mut self, id: &AssistantId, seen: u64, now: u64) -> Result<(), Fault> {
        let one = self.open_for_change(id, seen)?;
        one.archived = Some(now);
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Brings the assistant `id`, that was put away, back, as the caller saw it at revision `seen`. It comes back with the name that it had, or with `rename` where that is said. A name that another
    /// assistant of the scope has now, or had once and keeps (`naming`), is not taken back: the answer is `Fault::NameTaken` or `Fault::NameWasUsed` and nothing changes. The former names of the
    /// assistant that another has now are let go of, since a name that is another's cannot be kept for it.
    pub fn restore(&mut self, id: &AssistantId, seen: u64, rename: Option<&str>, now: u64) -> Result<(), Fault> {
        let name = rename.map(|raw| names::clean(raw).map_err(Fault::Name)).transpose()?;
        let one = self.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if one.is_active() {
            return Err(Fault::Scope("the assistant is in use: only one that was put away is brought back"));
        }
        if one.revision != seen {
            return Err(Fault::Stale { revision: one.revision });
        }
        let scope = one.scope.clone();
        self.name_is_free(&scope, name.as_deref().unwrap_or(&one.name), Some(id))?;
        if let Some(one) = self.assistants.iter_mut().find(|one| &one.id == id) {
            one.archived = None;
            one.revision += 1;
            one.restored_revision = Some(one.revision);
            one.changed = now;
        }
        if let Some(name) = name {
            let revision = self.get(id).map_or(seen, |one| one.revision);
            self.rename(id, &name, revision, now)?;
        }
        // A peer may have claimed a name and then renamed itself while this one was away.
        // Apply the same reservation rules to every alias as to the restored display name.
        let mut former = self.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?.former_names.clone();
        former.retain(|old| self.name_is_free(&scope, old, Some(id)).is_ok());
        if let Some(one) = self.assistants.iter_mut().find(|one| &one.id == id) {
            one.former_names = former;
        }
        Ok(())
    }

    /// Lets go of the assistant `id`, that was put away, as the caller saw it at revision `seen`: it is removed, and so is what it held. One that is in use is not let go of; it is put away first.
    #[cfg(any(test, test_support))]
    pub fn let_go(&mut self, id: &AssistantId, seen: u64) -> Result<(), Fault> {
        let at = self.assistants.iter().position(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        let one = &self.assistants[at];
        if one.is_active() {
            return Err(Fault::Scope("the assistant is in use: it is put away before it is let go of"));
        }
        if one.revision != seen {
            return Err(Fault::Stale { revision: one.revision });
        }
        self.assistants.remove(at);
        Ok(())
    }
}
