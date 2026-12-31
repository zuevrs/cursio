//! What ties an assistant to the conversation and the tasks it has in one Project with one agent on one account, and why none of it goes with it to another account.
//!
//! A `Binding` is one such tie: the part (the agent that talks, or the one that works), the Project that owns it, who it is for (`Identity`: the Computer, the agent and the NAME of the account's
//! folder, never anything inside it), the agent's own name for the conversation, and the ids of the tasks that were given in it. It holds ids and nothing of what was said: the history stays in the
//! agent's own files and in its Threads, and no token, login or permission is kept here.
//!
//! ## Changing who a binding is for
//!
//! A binding is never edited into another one. When an assistant is used under another identity (the person signed in as another account, the agent was changed) `bind` ends the old binding and makes
//! a new one: a new id, the next generation, and NOTHING of the old one (no conversation, no task). What an agent, a window or the memory remembers for a conversation (a permission that was
//! answered `always`, a note) is to be kept under the `BindingId` and never under the assistant's id, so that a new binding starts with none of it. The old binding is kept for a while, ended and
//! with its conversation and tasks, so that its conversation is still known to be its own and is never given to another binding: `owner_of_conversation` finds it, and says that it has ended.
//!
//! A binding is made only for a Project that the assistant is allowed in (`boundary`), on the assistant's own Computer, with the agent that is set up for that part (`agent`): it is no way round
//! either. A Project that is taken back ends its bindings, and an account that is gone ends the bindings that were made on it. Machine calls here do not change the assistant's revision: what a
//! form was opened at is what a person edits, and a conversation that is attached in between is no reason to refuse the form.

mod folders;
mod session_name;

use super::agent::Part;
use super::id::{AssistantId, BindingId, ProjectId};
use super::record::Assistant;
use super::snapshot::Snapshot;
use super::{Fault, MOST_ALLOWED};
#[cfg(any(test, test_support))]
use crate::vendors::session_actions::Target;
use serde::{Deserialize, Serialize};

/// The shared limit covers selected chats, additional chats and retired bindings. When there is no room the oldest that ended is let go of; none that is in use is.
pub const MOST_BINDINGS: usize = 2 * MOST_ALLOWED + 8;
/// The most tasks that a binding remembers: the newest. The tasks themselves are kept by whoever hands them out.
pub const MOST_TASKS: usize = 12;
/// The longest names, in bytes, of an agent's conversation, of a task and of a task in the agent's own words.
const MOST_CONVERSATION: usize = 200;
const MOST_TASK: usize = 64;
const MOST_NATIVE: usize = 100;
/// The longest name of an account's folder that is kept, in bytes.
const MOST_ACCOUNT: usize = 256;

/// Who a conversation is for: the Computer it runs on (empty for this one), the agent by the key of its card, and the account that agent is signed in as, by the NAME of the account's folder
/// and never anything inside it (empty where the agent has none to tell apart).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    #[serde(default)]
    pub host: String,
    pub agent: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
}

impl Identity {
    /// Who the session of `target` is for, as the Thread already knows it (`vendors::session_actions::Target`).
    #[cfg(any(test, test_support))]
    pub fn of(target: &Target) -> Identity {
        Identity { host: target.host.clone(), agent: target.agent.clone(), account: target.account.clone() }
    }
}

/// Why a binding is no longer in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    /// It was closed on purpose.
    Closed,
    /// The assistant was used under another identity, and the binding of that one took its place.
    Replaced,
    /// The account that it was made on is gone (signed out, removed).
    AccountGone,
    /// The Project was taken back from the assistant.
    ProjectTakenBack,
    /// Another agent was set up for the part: a conversation of the old agent is not one of the new.
    AgentChanged,
    /// Removed from the bot's history. Keep the claim so a late reply cannot recreate it.
    Removed,
}

/// When and why a binding ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retired {
    pub at: u64,
    pub why: Ended,
}

/// A task that was given in a binding: its id as whoever hands tasks out has it, and the agent's own name for it where the agent has one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRef {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<String>,
    #[serde(default)]
    pub at: u64,
}

/// One tie of an assistant to a conversation and tasks (see the module's words).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub id: BindingId,
    /// How many bindings of this assistant for this part and Project there were before it, and it: the first is 1.
    pub generation: u64,
    pub part: Part,
    /// The Project that owns it.
    pub project: ProjectId,
    pub who: Identity,
    /// The agent's own name for the conversation, once it said it. It is the one conversation of this binding for as long as the binding lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    /// The newest tasks that were given in it, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<TaskRef>,
    #[serde(default)]
    pub made: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired: Option<Retired>,
}

/// What is not the same between a binding and the use that is asked of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    /// The binding is no longer in use.
    Retired(Ended),
    /// It is of another Project.
    Project,
    /// It is of another Computer.
    Host,
    /// It is of another agent.
    Agent,
    /// It was made on another account: nothing of it is used on this one.
    Account,
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Mismatch::Retired(Ended::Removed) => "the Thread was removed",
            Mismatch::Retired(Ended::Closed) => "the binding was closed: bind again",
            Mismatch::Retired(Ended::Replaced) => "the binding was replaced by a newer one: use that one",
            Mismatch::Retired(Ended::AccountGone) => "the account that the binding was made on is gone: bind again on the account in use",
            Mismatch::Retired(Ended::ProjectTakenBack) => "the Project was taken back from the assistant: allow it again, then bind again",
            Mismatch::Retired(Ended::AgentChanged) => "another agent was set up for this part: bind again, and nothing of the old agent's conversation comes along",
            Mismatch::Project => "the binding is of another Project",
            Mismatch::Host => "the binding is of another Computer",
            Mismatch::Agent => "the binding is of another agent",
            Mismatch::Account => "the binding was made on another account: bind again, and nothing of the old one comes along",
        })
    }
}

pub fn valid_session(session: &str) -> bool {
    session_name::valid(session, MOST_CONVERSATION)
}

// Keep the choice in the owner's extension map so older records and callers
// constructing an ordinary binding need no new field. A provider mismatch
// alone is never evidence that a person picked a different seat.
const THREAD_HOMES: &str = "thread_homes_v1";
const THREAD_SEATS: &str = "thread_seats_v1";

#[derive(Serialize, Deserialize)]
struct ThreadSeat {
    owner: AssistantId,
    project: ProjectId,
    generation: u64,
    session: String,
    seat: super::record::Seat,
}

impl Assistant {
    /// Visits move a binding to the end of the record. Its generation stays
    /// fixed even if the clock goes back or several Threads start in one second.
    pub fn home_binding(&self, project: &ProjectId, archived: impl Fn(&Binding) -> bool) -> Option<&Binding> {
        let preferred = self.other.get(THREAD_HOMES).and_then(|map| map.get(project.as_str())).and_then(|id| id.as_str());
        self.bindings.iter().filter(|tie| tie.part == Part::Talks && &tie.project == project
            && tie.is_active() && tie.conversation.is_some() && !archived(tie))
            .min_by_key(|tie| (Some(tie.id.as_str()) != preferred, tie.generation, tie.id.as_str()))
    }

    pub fn thread_seat(&self, tie: &Binding) -> Option<super::record::Seat> {
        if tie.part != Part::Talks { return None }
        let Some(value) = self.other.get(THREAD_SEATS).and_then(|map| map.get(tie.id.as_str())) else {
            return (tie.who.agent == self.talks.agent).then(|| self.talks.clone());
        };
        let row: ThreadSeat = serde_json::from_value(value.clone()).ok()?;
        (row.owner == self.id && row.project == tie.project && row.generation == tie.generation
            && tie.conversation.as_ref() == Some(&row.session) && row.seat.agent == tie.who.agent
            && tie.who.account.is_empty() && tie.who.host.is_empty() && self.host.is_empty()
            && super::snapshot::seat(row.seat.clone(), "agent").ok().as_ref() == Some(&row.seat)
            && crate::vendors::by_key(&row.seat.agent).is_some()).then_some(row.seat)
    }

    fn selected_seat(&self, tie: &Binding) -> bool {
        self.other.get(THREAD_SEATS).is_some_and(|map| map.get(tie.id.as_str()).is_some())
    }
}

impl Binding {
    /// It is in use: it has not ended.
    pub fn is_active(&self) -> bool {
        self.retired.is_none()
    }

    /// Whether the binding may be used for `project` by `who`: it is in use and every part of who it is for is the same. Asked again at each use, with who is in front NOW, so that a conversation
    /// that was made on one account is never resumed on another.
    pub fn holds_for(&self, who: &Identity, project: &ProjectId) -> Result<(), Mismatch> {
        if let Some(retired) = self.retired {
            return Err(Mismatch::Retired(retired.why));
        }
        if &self.project != project {
            return Err(Mismatch::Project);
        }
        if self.who.host != who.host {
            return Err(Mismatch::Host);
        }
        if self.who.agent != who.agent {
            return Err(Mismatch::Agent);
        }
        if self.who.account != who.account {
            return Err(Mismatch::Account);
        }
        Ok(())
    }

    /// The session that this binding is, as the rest of the app names a session (`Target`): `folder` is the folder the Thread works in, and `restarts` how many times its program was begun
    /// again, which is what makes one start of the agent another (`Target::generation_of`).
    #[cfg(any(test, test_support))]
    pub fn target(&self, folder: &str, restarts: u32) -> Target {
        Target {
            host: self.who.host.clone(),
            project: folder.to_string(),
            agent: self.who.agent.clone(),
            account: self.who.account.clone(),
            session: self.conversation.clone(),
            generation: Target::generation_of(restarts, self.conversation.as_deref()),
        }
    }
}

impl Assistant {
    /// Ends every binding in use for `project`, as the moment `now`.
    pub(super) fn end_bindings_in(&mut self, project: &ProjectId, why: Ended, now: u64) {
        for one in self.bindings.iter_mut().filter(|one| one.retired.is_none_or(|end| end.why == Ended::Closed) && &one.project == project) {
            one.retired = Some(Retired { at: now, why });
        }
    }

    /// Ends every binding in use for `part`, as the moment `now`.
    pub(super) fn end_bindings_of(&mut self, part: Part, why: Ended, now: u64) {
        for one in self.bindings.iter_mut().filter(|one| one.retired.is_none_or(|end| end.why == Ended::Closed) && one.part == part) {
            one.retired = Some(Retired { at: now, why });
        }
    }
}

/// A word that names something of an agent's or of a task's, as it may be kept: made of the characters that such names are made of, none first that a command line takes for a flag, and no
/// longer than `most` bytes.
fn plain(raw: &str, what: &'static str, most: usize) -> Result<String, Fault> {
    let text = raw.trim();
    if !session_name::valid(text, most) {
        return Err(Fault::Text(format!("the {what} is not a name that can be kept: letters, digits and - _ . : @ + = only, up to {most} long, none empty")));
    }
    Ok(text.to_string())
}

/// `who` as it may be kept: kept exactly as the Thread says it, so that the same words are the same identity at every use. The name of an account is a folder's name, whatever it is made of, and is
/// never put into another form here; it has to be one line and no longer than `MOST_ACCOUNT`.
fn identity_of(who: &Identity) -> Result<Identity, Fault> {
    if who.account.len() > MOST_ACCOUNT || who.account.chars().any(char::is_control) || who.host.chars().any(char::is_control) {
        return Err(Fault::Text(format!("who the binding is for cannot be kept: names on one line, and an account's name up to {MOST_ACCOUNT} bytes")));
    }
    Ok(who.clone())
}

impl Snapshot {
    /// Where the binding `binding` of the assistant `id` is, for a change: the assistant has to be there and in use, and the binding has to be one of its own.
    fn slot_of(&self, id: &AssistantId, binding: &BindingId) -> Result<(usize, usize), Fault> {
        let at = self.assistants.iter().position(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if !self.assistants[at].is_active() {
            return Err(Fault::Archived(id.clone()));
        }
        let slot = self.assistants[at].bindings.iter().position(|one| &one.id == binding).ok_or_else(|| Fault::NoBinding(binding.clone()))?;
        Ok((at, slot))
    }

    /// The binding in use of the assistant `id` for `part` in `project`, if it has one.
    pub fn binding_of(&self, id: &AssistantId, part: Part, project: &ProjectId) -> Option<&Binding> {
        let owner = self.get(id)?;
        owner.bindings.iter().rev().find(|one| one.is_active() && one.part == part && &one.project == project
            && !owner.selected_seat(one))
    }

    /// The binding `binding` of the assistant `id`, for a use by `who` in `project` now: the assistant is in use, the binding is its own and in use, and it was made for exactly this identity.
    /// A conversation that was made on one account is refused on another (`Mismatch::Account`), whatever the assistant's other bindings are.
    pub fn binding_for_use(&self, id: &AssistantId, binding: &BindingId, who: &Identity, project: &ProjectId) -> Result<&Binding, Fault> {
        let one = self.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if !one.is_active() {
            return Err(Fault::Archived(id.clone()));
        }
        let found = one.bindings.iter().find(|have| &have.id == binding).ok_or_else(|| Fault::NoBinding(binding.clone()))?;
        found.holds_for(who, project).map_err(Fault::Binding)?;
        if one.bound_folder(project).is_none() {
            return Err(Fault::Binding(Mismatch::Project));
        }
        if one.host != who.host {
            return Err(Fault::Binding(Mismatch::Host));
        }
        if (found.part == Part::Talks && one.thread_seat(found).is_none())
            || (found.part != Part::Talks && one.seat_for(found.part).agent != who.agent) {
            return Err(Fault::Binding(Mismatch::Agent));
        }
        Ok(found)
    }

    /// Ties the assistant `id` to `who` for `part` in `project`, and says the binding. Where it already has a binding in use for that part and Project that is for this very identity, that is the one;
    /// where it has one for another identity, that one ends (`Ended::Replaced`) and a new one is made, of the next generation and with nothing of the old one in it.
    pub fn bind(&mut self, id: &AssistantId, part: Part, project: &ProjectId, who: &Identity, now: u64) -> Result<BindingId, Fault> {
        let at = self.assistants.iter().position(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        let who = identity_of(who)?;
        {
            let one = &self.assistants[at];
            if !one.is_active() {
                return Err(Fault::Archived(id.clone()));
            }
            if who.host != one.host {
                return Err(Fault::Scope("the binding is for another Computer than the assistant's"));
            }
            if who.agent != one.seat_for(part).agent {
                return Err(Fault::Scope("the binding is for another agent than the one set up for that part"));
            }
            if one.bound_folder(project).is_none() {
                return Err(Fault::Scope("the assistant is not allowed in that Project"));
            }
            let same = |have: &&Binding| !one.selected_seat(have) && have.is_active() && have.part == part && &have.project == project;
            if let Some(have) = one.bindings.iter().rev().find(same)
                && have.who == who
            {
                return Ok(have.id.clone());
            }
        }
        self.allocate_binding(at, part, project, who, now, true)
    }

    /// Only an explicit new chat can add another live conversation. Its parent
    /// must still belong to this seat when the agent finally returns a session.
    pub(super) fn sibling(&mut self, id: &AssistantId, parent: &BindingId, project: &ProjectId, who: &Identity, now: u64) -> Result<BindingId, Fault> {
        let (at, slot) = self.slot_of(id, parent)?;
        let one = &self.assistants[at];
        let source = &one.bindings[slot];
        source.holds_for(who, project).map_err(Fault::Binding)?;
        if source.part != Part::Talks || source.conversation.is_none() || one.host != who.host
            || one.seat_for(Part::Talks).agent != who.agent || one.bound_folder(project).is_none()
        {
            return Err(Fault::Scope("the original conversation is unavailable"));
        }
        self.allocate_binding(at, Part::Talks, project, identity_of(who)?, now, false)
    }

    pub(super) fn attach_side(&mut self, choice: &super::permit::SideThread, session: &str, now: u64) -> Result<BindingId, Fault> {
        let (at, _) = self.slot_of(&choice.owner, &choice.parent.id)?;
        let who = Identity { agent: choice.seat.agent.clone(), ..Identity::default() };
        let key = self.allocate_binding(at, Part::Talks, &choice.parent.project, identity_of(&who)?, now, false)?;
        self.attach_conversation(&choice.owner, &key, session)?;
        let one = &mut self.assistants[at];
        let binding = one.bindings.last().ok_or_else(|| Fault::NoBinding(key.clone()))?;
        let row = ThreadSeat { owner: one.id.clone(), project: binding.project.clone(), generation: binding.generation,
            session: session.to_owned(), seat: choice.seat.clone() };
        let seats = one.other.entry(THREAD_SEATS).or_insert_with(|| serde_json::json!({}))
            .as_object_mut().ok_or(Fault::Scope("invalid Thread choices"))?;
        seats.retain(|id, _| one.bindings.iter().any(|tie| tie.id.as_str() == id));
        seats.insert(key.as_str().to_owned(), serde_json::to_value(row).map_err(|_| Fault::Scope("invalid Thread choice"))?);
        Ok(key)
    }

    fn allocate_binding(&mut self, at: usize, part: Part, project: &ProjectId, who: Identity, now: u64, replace: bool) -> Result<BindingId, Fault> {
        let fresh = BindingId::fresh(|taken| self.assistants.iter().any(|one| one.bindings.iter().any(|have| &have.id == taken))).ok_or(Fault::NoId)?;
        let one = &mut self.assistants[at];
        let generation = one.bindings.iter().filter(|have| have.part == part && &have.project == project).map(|have| have.generation).max().unwrap_or(0).checked_add(1).ok_or(Fault::NoId)?;
        for have in one.bindings.iter_mut().filter(|have| replace && have.is_active() && have.part == part && &have.project == project) {
            have.retired = Some(Retired { at: now, why: Ended::Replaced });
        }
        if one.bindings.len() >= MOST_BINDINGS {
            match one.bindings.iter().position(|have| !have.is_active()) {
                Some(oldest) => {
                    one.bindings.remove(oldest);
                }
                None => return Err(Fault::Full { what: "bindings", most: MOST_BINDINGS }),
            }
        }
        one.bindings.push(Binding { id: fresh.clone(), generation, part, project: project.clone(), who, conversation: None, tasks: Vec::new(), made: now, retired: None });
        Ok(fresh)
    }

    /// Records the agent's own name for the conversation of the binding `binding`. A binding has one conversation for as long as it lasts: the same name again changes nothing, another is refused
    /// (bind again for a new conversation), and a conversation that another binding has, one that has ended too, is never given to this one.
    pub fn attach_conversation(&mut self, id: &AssistantId, binding: &BindingId, conversation: &str) -> Result<(), Fault> {
        if !valid_session(conversation) {
            return Err(Fault::Text("invalid conversation identifier".into()));
        }
        let conversation = conversation.to_owned();
        let (at, slot) = self.slot_of(id, binding)?;
        let have = &self.assistants[at].bindings[slot];
        if let Some(retired) = have.retired {
            return Err(Fault::Binding(Mismatch::Retired(retired.why)));
        }
        match &have.conversation {
            Some(same) if *same == conversation => return Ok(()),
            Some(_) => return Err(Fault::Scope("the binding has its conversation already: bind again for another")),
            None => {}
        }
        let owned = self.assistants.iter().flat_map(|one| one.bindings.iter()).any(|other| {
            &other.id != binding && other.who.host == have.who.host && other.who.agent == have.who.agent && other.conversation.as_deref() == Some(conversation.as_str())
        });
        if owned {
            return Err(Fault::Scope("that conversation belongs to another binding"));
        }
        self.assistants[at].bindings[slot].conversation = Some(conversation);
        Ok(())
    }

    /// Records that the task `task` (and what the agent calls it, where it says) was given in the binding `binding`. The newest `MOST_TASKS` are kept. A task is given in one binding: the same task
    /// again in the same one changes nothing, and in another is refused.
    pub fn attach_task(&mut self, id: &AssistantId, binding: &BindingId, task: &str, native: Option<&str>, now: u64) -> Result<(), Fault> {
        let task = plain(task, "task", MOST_TASK)?;
        let native = native.map(|native| plain(native, "agent's name for the task", MOST_NATIVE)).transpose()?;
        let (at, slot) = self.slot_of(id, binding)?;
        if let Some(retired) = self.assistants[at].bindings[slot].retired {
            return Err(Fault::Binding(Mismatch::Retired(retired.why)));
        }
        if self.assistants[at].bindings[slot].tasks.iter().any(|have| have.id == task) {
            return Ok(());
        }
        if self.assistants.iter().flat_map(|one| one.bindings.iter()).any(|other| other.tasks.iter().any(|have| have.id == task)) {
            return Err(Fault::Scope("that task was given in another binding"));
        }
        let tasks = &mut self.assistants[at].bindings[slot].tasks;
        tasks.push(TaskRef { id: task, native, at: now });
        if tasks.len() > MOST_TASKS {
            tasks.remove(0);
        }
        Ok(())
    }

    /// Local history edits may include the previous agent. They never grant permission to resume it.
    pub fn can_manage_thread(&self, id: &AssistantId, revision: u64, tie: &Binding) -> bool {
        let Some(one) = self.get(id).filter(|one| one.is_active() && one.revision == revision) else { return false };
        if super::reopen::eligible(self, id, tie) { return true }
        let Some(session) = tie.conversation.as_deref().filter(|s| valid_session(s)) else { return false };
        tie.part == Part::Talks && tie.retired.is_some_and(|end| end.why == Ended::AgentChanged)
            && super::opening::readable(self) && one.host.is_empty() && tie.who.host.is_empty() && tie.who.account.is_empty()
            && one.bindings.contains(tie)
            && one.allowed.iter().any(|place| place.project == tie.project
                && one.check_use("", std::path::Path::new(&place.root)).is_ok_and(|clear| clear.project == tie.project))
            && self.all().iter().flat_map(|owner| &owner.bindings).filter(|other|
                other.id == tie.id || other.conversation.as_deref() == Some(session)).count() == 1
    }

    /// Keep a deliberate Home choice independent of visit order and provider identity.
    pub fn set_thread_home(&mut self, id: &AssistantId, revision: u64, tie: &Binding) -> Result<(), Fault> {
        let (at, slot) = self.slot_of(id, &tie.id)?;
        if self.assistants[at].revision != revision || !super::reopen::eligible(self, id, tie) {
            return Err(Fault::NoBinding(tie.id.clone()));
        }
        let owner = &mut self.assistants[at];
        let homes = owner.other.entry(THREAD_HOMES).or_insert_with(|| serde_json::json!({}))
            .as_object_mut().ok_or(Fault::Scope("invalid Thread choices"))?;
        homes.retain(|project, _| owner.allowed.iter().any(|p| p.project.as_str() == project));
        homes.insert(tie.project.as_str().to_owned(), tie.id.as_str().into());
        // Explicitly choosing a closed conversation restores it as the Project's Home.
        owner.bindings[slot].retired = None;
        Ok(())
    }

    /// Archive releases the active route but remains recoverable through an explicit visit.
    /// Removal also retires closed rows so neither a refresh nor a stale visit can restore one.
    pub fn put_thread_away(&mut self, id: &AssistantId, revision: u64, tie: &Binding, remove: bool, now: u64) -> Result<(), Fault> {
        let (at, slot) = self.slot_of(id, &tie.id)?;
        if !self.can_manage_thread(id, revision, tie) { return Err(Fault::NoBinding(tie.id.clone())) }
        if !remove { return self.close_binding(id, &tie.id, now) }
        let owner = &mut self.assistants[at];
        owner.bindings[slot].retired = Some(Retired { at: now, why: Ended::Removed });
        if let Some(homes) = owner.other.get_mut(THREAD_HOMES).and_then(|map| map.as_object_mut())
            && homes.get(tie.project.as_str()).and_then(|key| key.as_str()) == Some(tie.id.as_str())
        {
            homes.remove(tie.project.as_str());
        }
        Ok(())
    }

    /// Ends the binding `binding` on purpose. One that ended already stays as it ended.
    pub fn close_binding(&mut self, id: &AssistantId, binding: &BindingId, now: u64) -> Result<(), Fault> {
        let (at, slot) = self.slot_of(id, binding)?;
        let one = &mut self.assistants[at].bindings[slot];
        if one.is_active() && one.part == Part::Talks && one.conversation.is_none() && one.tasks.is_empty() {
            self.assistants[at].bindings.remove(slot);
        } else if one.is_active() {
            one.retired = Some(Retired { at: now, why: Ended::Closed });
        }
        Ok(())
    }

    /// Ends every binding in use that was made on the account `account` of `agent` on the Computer `host`, for every assistant (an archived one too: it is brought back to what is true), and says
    /// how many ended. The assistants themselves are as they were.
    pub fn end_account(&mut self, host: &str, agent: &str, account: &str, now: u64) -> usize {
        let mut ended = 0;
        for one in self.assistants.iter_mut().flat_map(|one| one.bindings.iter_mut()) {
            if one.retired.is_none_or(|end| end.why == Ended::Closed)
                && one.who.host == host && one.who.agent == agent && one.who.account == account
            {
                one.retired = Some(Retired { at: now, why: Ended::AccountGone });
                ended += 1;
            }
        }
        ended
    }

    /// The assistant and the binding that have the conversation `conversation` of `agent` on the Computer `host`, one that ended too (`Binding::retired` says). None where no binding has it.
    pub fn owner_of_conversation(&self, host: &str, agent: &str, conversation: &str) -> Option<(&Assistant, &Binding)> {
        self.assistants.iter().find_map(|one| {
            one.bindings.iter().find(|have| have.who.host == host && have.who.agent == agent && have.conversation.as_deref() == Some(conversation)).map(|have| (one, have))
        })
    }

    /// The workspace routes live panes by session alone. A close releases
    /// that route to another provider, but never transfers provider ownership.
    pub(super) fn live_bindings(&self) -> impl Iterator<Item = (&Assistant, &Binding)> {
        self.all().iter().flat_map(|one| {
            one.bindings.iter().filter(|tie| tie.is_active()).map(move |tie| (one, tie))
        })
    }

    /// Never pick a live row over an archived duplicate from the same provider.
    pub fn sole_holder_of(&self, session: &str) -> Option<(&Assistant, &Binding)> {
        if !valid_session(session) || !super::opening::readable(self) {
            return None;
        }
        let mut holders = self.live_bindings().filter(|(_, tie)| tie.conversation.as_deref() == Some(session));
        let (owner, tie) = holders.next()?;
        if !owner.is_active() || holders.next().is_some() {
            return None;
        }
        let conflict = self.all().iter().flat_map(|one| &one.bindings).any(|other| {
            !other.is_active() && other.who.agent == tie.who.agent && other.conversation.as_deref() == Some(session)
        });
        (!conflict).then_some((owner, tie))
    }

    /// The assistant and the binding that the task `task` was given in, one that ended too.
    #[cfg(any(test, test_support))]
    pub fn owner_of_task(&self, task: &str) -> Option<(&Assistant, &Binding)> {
        self.assistants.iter().find_map(|one| one.bindings.iter().find(|have| have.tasks.iter().any(|given| given.id == task)).map(|have| (one, have)))
    }
}
