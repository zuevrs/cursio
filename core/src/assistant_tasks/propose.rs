//! Writing a task down: the one place that turns what an assistant or a person asked for into a task, after the assistant's own rules have been asked.
//!
//! The task is written before anything is started, with who does it and as which account, where, and with what brief, so that what a person is shown to say yes to is what is kept and is
//! what a start later checks (`Basis`). Nothing is started here, no grant is asked for and no model is called: a task that is written down is a row in a file.

use super::Fault;
use super::life::{Draft, Proposed};
use super::limits::Limits;
use super::record::{Access, Caller, Executor, Origin};
use super::refusal::Refused;
use super::store::Tasks;
use crate::assistants::agent::{Facts, Part};
use crate::assistants::binding::Identity;
use crate::assistants::id::AssistantId;
use crate::assistants::permit::Ask;
use crate::assistants::snapshot::Snapshot;
use std::path::Path;

/// What is asked for.
#[derive(Clone, Copy, Debug)]
pub struct Proposal<'a> {
    /// The assistant that is answerable for the task. It works with its working part's agent: no other agent takes its place.
    pub owner: &'a AssistantId,
    /// The Thread that hands the task out and that its result is owed to.
    pub caller: &'a Caller,
    pub origin: &'a Origin,
    /// What one press of the button, or one event, is known by, so that a second one is the same task. A scheduled run is known by its Automation and its run, and gives none.
    pub press: Option<&'a str>,
    /// The Computer the work is to run on (empty for this one), and the account that the agent is signed in as there.
    pub host: &'a str,
    pub account: &'a str,
    /// The folder of the project that the work is about.
    pub folder: &'a Path,
    pub access: Access,
    pub title: &'a str,
    /// The brief that the Thread is given, exactly as the person is shown it.
    pub packet: &'a str,
}

/// The most bytes of a brief. What is longer is refused, never cut: a cut brief is not what was previewed.
pub const MOST_PACKET: usize = 16 * 1024;

/// The brief as it may be kept: something to say, no longer than `MOST_PACKET`, and nothing in it that a terminal would take for a command (a line break and a tab are text, the rest of
/// the control characters are not).
pub(super) fn packet_ok(text: &str) -> Result<(), Fault> {
    if text.trim().is_empty() {
        return Err(Fault::Text("the brief is empty".to_string()));
    }
    if text.len() > MOST_PACKET {
        return Err(Fault::Text(format!("the brief is longer than {MOST_PACKET} bytes: give the task less to start from")));
    }
    if text.chars().any(|one| one.is_control() && !matches!(one, '\n' | '\r' | '\t')) {
        return Err(Fault::Text("the brief has control characters in it".to_string()));
    }
    Ok(())
}

impl Tasks {
    /// Writes the task that `ask` says down, in the place `Proposed`, and says its id. Asked of `people` first: the assistant has to be in use, the folder one that it was allowed in, on this
    /// Computer, and its working part's agent the one that was set up and usable (`Snapshot::permit`, read again now). A press that made a task already finds it: the same task is answered and
    /// nothing is added.
    pub fn propose(&self, people: &Snapshot, facts: &Facts, limits: &Limits, ask: &Proposal) -> Result<Proposed, Refused> {
        self.propose_with_image(people, facts, limits, ask, None)
    }

    pub(crate) fn propose_with_image(&self, people: &Snapshot, facts: &Facts, limits: &Limits, ask: &Proposal,
        image: Option<&crate::assistant_grants::packet::Attachment>) -> Result<Proposed, Refused> {
        let press = match (ask.origin.scheduled_key(), ask.press) {
            (Some(key), None) => key,
            (Some(_), Some(_)) => return Err(Fault::Text("a scheduled run is known by its Automation and its run, not by a press".to_string()).into()),
            (None, Some(press)) => press.to_string(),
            (None, None) => return Err(Fault::Text("a task asked for on demand needs the key of the press that asked".to_string()).into()),
        };
        let press = super::line(&press, "press key", false)?;
        let title = super::line(ask.title, "title", false)?;
        packet_ok(ask.packet)?;
        let caller = Caller {
            host: super::line(&ask.caller.host, "Computer", true)?,
            agent: super::line(&ask.caller.agent, "agent", false)?,
            thread: super::line(&ask.caller.thread, "Thread", false)?,
            binding: ask.caller.binding.clone(),
        };
        let owner = people.get(ask.owner).ok_or_else(|| Refused::Assistant(crate::assistants::permit::Refused::Assistant(crate::assistants::Fault::Unknown(ask.owner.clone()))))?;
        let who = Identity { host: ask.host.to_string(), agent: owner.seat_for(Part::Works).agent.clone(), account: ask.account.to_string() };
        let permit = people.permit(&Ask { assistant: ask.owner, part: Part::Works, folder: ask.folder, who: &who, binding: None, facts }).map_err(Refused::Assistant)?;
        if let Some((other, _)) = people.owner_of_conversation(&caller.host, &caller.agent, &caller.thread)
            && &other.id != ask.owner
        {
            return Err(Refused::ForeignThread);
        }
        let draft = Draft {
            press,
            origin: ask.origin.clone(),
            owner: ask.owner.clone(),
            caller,
            executor: Executor { agent: permit.ready.key.to_string(), model: permit.ready.model.clone() },
            host: who.host.clone(),
            account: who.account.clone(),
            project: permit.cleared.project.clone(),
            folder: permit.cleared.folder.to_string_lossy().into_owned(),
            access: ask.access,
            title,
            packet: ask.packet.to_string(),
        };
        Ok(self.change(|book, now| match image {
            Some(_) => book.propose_with_image(draft, limits, now, image),
            None => book.propose(draft, limits, now),
        })?)
    }
}
