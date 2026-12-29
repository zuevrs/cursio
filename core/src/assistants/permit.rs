//! The one question that is asked at each use of an assistant: may this assistant, in this folder, as this agent on this account, do this part of its work now?
//!
//! What hands an assistant work asks it before a Thread is started for the assistant and again before a conversation is gone back to, and acts on nothing else: the answers of the modules that
//! it is made of are read AGAIN every time and none is kept from the time before. In this order, and the first that is wrong is what is said, with what to do about it:
//!
//! 1. the assistant is there and in use;
//! 2. the folder is one that it was allowed in, on its own Computer, and is still the folder that was allowed (`boundary`: the disk is looked at now);
//! 3. the agent that would run is the agent that was set up for this part (no other takes its place), and it can be used with what is in hand about it now (`agent`: no network is asked, nothing is started);
//! 4. where a conversation is gone back to, its binding is in use, is of this part and Project, and was made for exactly who is in front now (`binding`: another account gets nothing of it).
//!
//! A `Permit` is a view of that moment. It is no leave to keep: the next use asks again.

use super::Fault;
use super::agent::{Blocked, Facts, Part, Ready, Standing};
use super::binding::{Binding, Identity};
use super::boundary::{Cleared, Denied};
use super::id::{AssistantId, BindingId};
use super::record::Assistant;
use super::snapshot::Snapshot;
use std::path::Path;

/// What a use is, as the one who asks knows it at the moment of asking.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    pub assistant: &'a AssistantId,
    pub part: Part,
    /// The folder that the work is in, on the Computer that `who` names.
    pub folder: &'a Path,
    /// Who it would run as: the Computer, the agent by the key of its card, and the account (`Identity::of` makes it from a session's `Target`).
    pub who: &'a Identity,
    /// The binding that a conversation is gone back to by; none where a new one is begun (it is made with `Store::bind` once the agent says its conversation).
    pub binding: Option<&'a BindingId>,
    /// What is in hand about the agent now (`agent::Facts`); what is left out is not confirmed and is no refusal.
    pub facts: &'a Facts<'a>,
}

/// What a use may go on with, for the moment it was asked in.
#[derive(Debug, PartialEq)]
pub struct Permit<'a> {
    pub assistant: &'a Assistant,
    /// The Project, and the real place of its folder and of the folder that was asked about: the work runs in `cleared.folder`.
    pub cleared: Cleared,
    /// The agent and model that were set up, and what could not be confirmed of them.
    pub ready: Ready,
    /// The binding that was asked for, as it is.
    pub binding: Option<&'a Binding>,
}

/// Why a use is not permitted, and what to do about it where there is something to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// There is no such assistant, or it is archived (the fault says which).
    Assistant(Fault),
    /// The folder or the Computer is not the assistant's (`boundary`).
    Place(Denied),
    /// The agent that would run is not the one that was set up for this part. No other agent takes its place; the assistant is set up again to use another.
    OtherAgent { set_up: String },
    /// The agent that was set up cannot be used now: what is the matter and the one thing to do (`agent`).
    Agent(Blocked),
    /// The binding is not for this use, or is not this assistant's (`binding`).
    Binding(Fault),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Assistant(fault) | Refused::Binding(fault) => std::fmt::Display::fmt(fault, out),
            Refused::Place(denied) => std::fmt::Display::fmt(denied, out),
            Refused::OtherAgent { set_up } => write!(out, "this assistant is set up with {set_up} for this part: another agent does not take its place, so set the assistant up again to use it"),
            Refused::Agent(blocked) => out.write_str(&blocked.words),
        }
    }
}

impl Snapshot {
    /// Whether the use that `ask` says may go on now, and what it may rely on (see the module's words for what is asked, in what order). Nothing is changed, started or tried in another way.
    pub fn permit<'a>(&'a self, ask: &Ask<'_>) -> Result<Permit<'a>, Refused> {
        if !super::opening::readable(self) {
            return Err(Refused::Assistant(super::opening::missing_owner(self, ask.assistant)));
        }
        let one = self.get(ask.assistant).ok_or_else(|| Refused::Assistant(Fault::Unknown(ask.assistant.clone())))?;
        if !one.is_active() {
            return Err(Refused::Assistant(Fault::Archived(one.id.clone())));
        }
        let cleared = one.check_use(&ask.who.host, ask.folder).map_err(Refused::Place)?;
        let set_up = &one.seat_for(ask.part).agent;
        if &ask.who.agent != set_up {
            return Err(Refused::OtherAgent { set_up: set_up.clone() });
        }
        let ready = match one.standing(ask.part, ask.facts) {
            Standing::Ready(ready) => ready,
            Standing::Blocked(blocked) => return Err(Refused::Agent(blocked)),
        };
        let binding = match ask.binding {
            None => None,
            Some(binding) => {
                let found = self.binding_for_use(&one.id, binding, ask.who, &cleared.project).map_err(Refused::Binding)?;
                if found.part != ask.part {
                    return Err(Refused::Binding(Fault::Scope("the binding is for the other part of this assistant's work")));
                }
                Some(found)
            }
        };
        Ok(Permit { assistant: one, cleared, ready, binding })
    }
}
