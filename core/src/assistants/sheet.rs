//! What the sheet that makes or changes an assistant asks, and what it makes of the answers.
//!
//! The window draws the sheet and keeps what a person typed and chose in it (`Fields`); this file says what is still missing, what the answers make (a `Draft`), what a change of them costs
//! the assistant's conversations (`consequences`) and how they are saved: a new assistant, or a change of the one that was opened at a revision, in ONE write (`save`), so that a step that is
//! refused (a folder that is gone, a name that is taken) leaves the steps before it unwritten too. Nothing here starts an agent, opens a Thread or makes a task: an assistant that is made
//! is a row of data until a person opens it.

use super::Fault;
use super::agent::Part;
use super::boundary;
use super::id::AssistantId;
use super::lifecycle::Edit;
use super::names;
use super::record::{Allowed, Assistant, Draft, Scope, Seat};
use super::snapshot::Snapshot;
use super::store::{Store, is_home};
use std::path::{Path, PathBuf};

/// Which assistant a sheet is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// One that is not made yet.
    New,
    /// The one that was opened at this revision: a sheet that sat open is refused when the assistant was changed meanwhile (`Fault::Stale`).
    Edit { id: AssistantId, seen: u64 },
}

/// Whose an assistant is, as the sheet asks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The person's own, used in the Projects that were named for it.
    Personal,
    /// One Project's, used in that Project alone.
    Project,
}

impl Reach {
    /// What the record says of whose it is.
    pub fn of(scope: &Scope) -> Reach {
        match scope {
            Scope::Personal => Reach::Personal,
            Scope::Project { .. } => Reach::Project,
        }
    }
}

/// What a sheet holds while it is open: what was typed and chosen, none of it checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fields {
    pub name: String,
    /// What it is for, in a few words, on one line.
    pub role: String,
    pub conversation_rules: String,
    pub reach: Reach,
    /// The key of the card of the agent that it talks with; empty until one is chosen.
    pub agent: String,
    /// The model of that agent; empty for the agent's own choice.
    pub model: String,
    /// The key of the card of the agent that does its work where that is another; empty where the one it talks with does it.
    pub works_agent: String,
    pub works_model: String,
    /// The folders of its Projects: the one of a Project's own assistant; for a personal one the Projects it may be used in, none until a person allows one.
    pub folders: Vec<PathBuf>,
}

/// What a sheet still needs before it can be saved: the first thing that is missing, in the order that a person fills it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Name,
    Agent,
    /// A Project's own assistant needs its Project.
    Project,
}

fn seat_of(agent: &str, model: &str) -> Seat {
    Seat { agent: agent.trim().to_string(), model: Some(model.trim().to_string()).filter(|model| !model.is_empty()) }
}

/// Locate a text refusal using the same validators as the write, without matching error messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidText {
    Rules,
    Role,
    Model,
    WorkModel,
}

impl Fields {
    pub fn invalid_text(&self) -> Option<InvalidText> {
        if names::conversation_rules(&self.conversation_rules).is_err() {
            return Some(InvalidText::Rules);
        }
        for (value, what, field) in [
            (self.role.as_str(), "role", InvalidText::Role),
            (self.model.trim(), "model", InvalidText::Model),
            (self.works_model.trim(), "model", InvalidText::WorkModel),
        ] {
            if names::line(value, what, true).is_err() {
                return Some(field);
            }
        }
        None
    }

    /// An empty sheet for an assistant of `reach`, with the Project of the folder that the person is in already named where there is one: they asked from there. Where none is named a personal
    /// assistant is made all the same, and works in a folder of its own (`settle_home`).
    pub fn empty(reach: Reach, folder: Option<PathBuf>) -> Fields {
        Fields { name: String::new(), role: String::new(), conversation_rules: String::new(), reach, agent: String::new(), model: String::new(), works_agent: String::new(), works_model: String::new(), folders: folder.into_iter().collect() }
    }

    /// The sheet of an assistant that is kept: what it is now, to be changed.
    pub fn of(one: &Assistant) -> Fields {
        let works = one.works.as_ref();
        Fields {
            name: one.name.clone(),
            role: one.role.clone(),
            conversation_rules: one.conversation_rules.clone(),
            reach: Reach::of(&one.scope),
            agent: one.talks.agent.clone(),
            model: one.talks.model.clone().unwrap_or_default(),
            works_agent: works.map(|seat| seat.agent.clone()).unwrap_or_default(),
            works_model: works.and_then(|seat| seat.model.clone()).unwrap_or_default(),
            // The folder of its own that a personal assistant works in where it has no Project (`settle_home`) is no Project that a person named: the sheet does not show it.
            folders: one.allowed.iter().filter(|allowed| !one.host.is_empty() || !is_home(&allowed.root)).map(|allowed| PathBuf::from(&allowed.root)).collect(),
        }
    }

    /// The first thing that is missing, none when the sheet can be saved as far as what it holds goes (what the disk and the other assistants say is `save`'s). A Project's own assistant needs its
    /// Project; a personal one needs none: where none is chosen it works in a folder of its own until one is allowed to it (`settle_home`).
    pub fn missing(&self) -> Option<Missing> {
        if self.name.trim().is_empty() {
            Some(Missing::Name)
        } else if self.agent.trim().is_empty() {
            Some(Missing::Agent)
        } else if self.reach == Reach::Project && self.folders.is_empty() {
            Some(Missing::Project)
        } else {
            None
        }
    }

    /// The agent that it talks with and the one that does its work, where that is another one: the same agent with the same model is the one agent. A model typed for the work where «the same
    /// agent» is chosen is that agent's, and is kept: the line has to say the other model, and a word that the sheet takes and then drops is a fault.
    fn seats(&self) -> (Seat, Option<Seat>) {
        let talks = seat_of(&self.agent, &self.model);
        let works_agent = if self.works_agent.trim().is_empty() && !self.works_model.trim().is_empty() { &self.agent } else { &self.works_agent };
        let works = Some(seat_of(works_agent, &self.works_model)).filter(|seat| !seat.agent.is_empty() && *seat != talks);
        (talks, works)
    }

    /// Compare a post-save read with the normalized draft. In particular a
    /// model-only executor is stored with its conversation provider filled in.
    pub fn matches_saved(&self, one: &Assistant) -> bool {
        let mut saved = Self::of(one);
        let mut expected = self.clone();
        let (talks, works) = self.seats();
        expected.agent = talks.agent;
        expected.model = talks.model.unwrap_or_default();
        expected.works_agent = works.as_ref().map(|seat| seat.agent.clone()).unwrap_or_default();
        expected.works_model = works.and_then(|seat| seat.model).unwrap_or_default();
        let Ok(name) = names::clean(&self.name) else { return false };
        expected.name = name;
        expected.role = crate::fold::form(self.role.trim()).into_owned();
        expected.conversation_rules = crate::fold::form(self.conversation_rules.trim()).into_owned();
        expected.folders.sort();
        saved.folders.sort();
        expected == saved
    }

    /// The Projects of the folders, each made from the folder as it is NOW (`boundary::grant`): the same Project named twice is one.
    fn grants(&self, host: &str, now: u64) -> Result<Vec<Allowed>, Fault> {
        if !host.is_empty() {
            let bad = || Fault::Text(super::remote::RemoteFault::NoRemoteFolder.to_string());
            let [folder] = self.folders.as_slice() else { return Err(bad()) };
            let root = folder.to_str().filter(|path| valid_remote_folder(path)).ok_or_else(bad)?;
            return Ok(vec![Allowed { project: super::id::ProjectId::of(host, folder), root: root.into(), folder: None, since: now }]);
        }
        let mut made: Vec<Allowed> = Vec::new();
        for folder in &self.folders {
            let one = boundary::grant(host, folder, now).map_err(Fault::Place)?;
            // A listed path can be replaced by a link after the picker closes.
            // A private home never becomes a visible Project through the form.
            if Path::new(&one.root).ancestors().any(|dir| dir.to_str().is_some_and(is_home)) {
                return Err(Fault::Place(boundary::Denied::NotAllowed));
            }
            if !made.iter().any(|have| have.project == one.project) {
                made.push(one);
            }
        }
        Ok(made)
    }

    /// What the sheet makes, at the moment `now`: the draft of the assistant, or why it cannot be made. The Computer is the one the sheet is opened on.
    pub fn draft(&self, host: &str, now: u64) -> Result<Draft, Fault> {
        let (talks, works) = self.seats();
        let allowed = self.grants(host, now)?;
        let scope = match self.reach {
            Reach::Personal => Scope::Personal,
            Reach::Project => match allowed.as_slice() {
                [one] => Scope::Project { project: one.project.clone() },
                _ => return Err(Fault::Scope("a Project's assistant has one Project: choose it")),
            },
        };
        Ok(Draft { name: self.name.clone(), role: self.role.clone(), scope, host: host.to_string(), talks, works, allowed })
    }
}

/// Match remote::plan_remote without interpreting a Unix path on the local filesystem.
pub fn valid_remote_folder(path: &str) -> bool {
    path.starts_with('/') && path.len() <= 4096 && !path.contains('\\') && !path.chars().any(char::is_control)
        && !path[1..].split('/').any(|part| matches!(part, "" | "." | ".."))
}

/// Saves what the sheet holds: a new assistant (`Form::New`), or the changes to the one that the sheet was opened for, from the revision it was opened at. All of it is written at once or none
/// of it is. Says the assistant.
pub fn save(store: &Store, form: &Form, fields: &Fields, host: &str) -> Result<AssistantId, Fault> {
    save_revision(store, form, fields, host).map(|(id, _)| id)
}

/// The window needs a usable place on return. Prepare it under the same
/// store lock so a failed home cannot publish a rename or withdraw a grant.
pub fn save_for_open(store: &Store, form: &Form, fields: &Fields, host: &str) -> Result<AssistantId, Fault> {
    save_with_skills(store, form, fields, host, |_, _| Ok(()))
}

pub fn save_with_skills(store: &Store, form: &Form, fields: &Fields, host: &str,
    seed: impl FnOnce(&AssistantId, &str) -> std::io::Result<()>) -> Result<AssistantId, Fault> {
    save_on_computer(store, form, fields, host, seed)
}

/// Change the destination and grants in the same transaction. Revoke even the
/// private home before changing host so bindings and pending work lose access.
pub fn save_on_computer(store: &Store, form: &Form, fields: &Fields, host: &str,
    seed: impl FnOnce(&AssistantId, &str) -> std::io::Result<()>) -> Result<AssistantId, Fault> {
    if names::line(host, "Computer's name", true)? != host {
        return Err(Fault::Text(super::remote::RemoteFault::UnconfiguredMachine.to_string()));
    }
    store.change(|snapshot, now| {
        let mut form = form.clone();
        if let Form::Edit { id, seen } = &mut form {
            let before = snapshot.open_for_change(id, *seen)?;
            if before.host != host {
                if before.scope != Scope::Personal { return Err(Fault::Scope("a Project's assistant keeps its Project")) }
                for place in before.allowed.clone() {
                    snapshot.revoke(id, *seen, &place.project, now)?;
                    *seen = revision_of(snapshot, id, *seen);
                }
                let one = snapshot.open_for_change(id, *seen)?;
                one.host = host.to_owned();
                one.revision += 1;
                one.changed = now;
                *seen = one.revision;
            }
        }
        let (id, revision) = apply_form(snapshot, &form, fields, host, now)?;
        let one = snapshot.get(&id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if matches!(form, Form::New) {
            seed(&id, &one.name).map_err(|error| Fault::Home(crate::io_words::why(&error)))?;
        }
        if may_settle_home(one) {
            let home = store.home_of(&id, &one.name);
            // Verify each directory below the store before descending into it.
            let owner = home.parent().ok_or(Fault::Scope("missing assistant directory"))?;
            let homes = owner.parent().ok_or(Fault::Scope("missing home directory"))?;
            for dir in [homes, owner, home.as_path()] {
                crate::atomic_file::private_folder(dir).map_err(|error| Fault::Home(crate::io_words::why_at(dir, &error)))?;
            }
            let grant = boundary::grant(&one.host, &home, now).map_err(Fault::Place)?;
            snapshot.grant(&id, revision, grant, now)?;
        }
        Ok(id)
    })
}

fn save_revision(store: &Store, form: &Form, fields: &Fields, host: &str) -> Result<(AssistantId, u64), Fault> {
    store.change(|snapshot, now| apply_form(snapshot, form, fields, host, now))
}

fn apply_form(snapshot: &mut Snapshot, form: &Form, fields: &Fields, host: &str, now: u64) -> Result<(AssistantId, u64), Fault> {
    let rules = names::conversation_rules(&fields.conversation_rules)?;
    let id = match form {
        Form::New => snapshot.create(fields.draft(host, now)?, now)?,
        Form::Edit { id, seen } => {
            change(snapshot, id, *seen, fields, now)?;
            id.clone()
        }
    };
    let at = revision_of(snapshot, &id, 0);
    let one = snapshot.open_for_change(&id, at)?;
    if one.conversation_rules != rules {
        one.conversation_rules = rules;
        if matches!(form, Form::Edit { .. }) {
            one.revision += 1;
            one.changed = now;
        }
    }
    Ok((id, one.revision))
}

/// Allows ONE Project to a personal assistant that is kept, and changes nothing else of it: the answer to "choose a Project for it" where it has none. The folder is looked at now
/// (`boundary::grant`), and an assistant that is already allowed there is left as it is. A Project's own assistant has its one Project for good, and one that was put away is not allowed
/// anything until it is brought back.
pub fn allow(store: &Store, id: &AssistantId, folder: &Path) -> Result<AssistantId, Fault> {
    store.change(|snapshot, now| {
        let before = snapshot.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?.clone();
        if !before.is_active() {
            return Err(Fault::Archived(id.clone()));
        }
        if before.scope != Scope::Personal {
            return Err(Fault::Scope("a Project's assistant has its one Project: it is not allowed in another"));
        }
        let want = boundary::grant(&before.host, folder, now).map_err(Fault::Place)?;
        if !before.allowed.iter().any(|have| have.project == want.project) {
            snapshot.grant(id, before.revision, want, now)?;
        }
        Ok(id.clone())
    })
}

/// Whether `one` may be given a folder of its own to work in (`settle_home`): a personal assistant that is in use and is allowed nowhere. A Project's own assistant has its Project, one that has any
/// allowance has a place to work already, and one that was put away is brought back first.
pub fn may_settle_home(one: &Assistant) -> bool {
    one.is_active() && one.scope == Scope::Personal && one.allowed.is_empty()
}

/// Gives a personal assistant that is allowed in nothing a folder of its own to work in (`Store::home_of`): made now, empty, and allowed to it alone, so that it can be talked to with no Project and
/// reaches none of the person's. It is no Project that anyone named (`is_home`: the sheet does not show it and a change of the Projects leaves it). It allows nothing else: a Project that was taken back
/// from the assistant stays taken back, and what was tied to it stays ended. An assistant that has any allowance, and one that is a Project's own, is left as it is (`may_settle_home`). Says whether a
/// folder was made. Where it cannot be made the answer is `Fault::Home` with the reason, and nothing is allowed: the assistant stays as it was, allowed nowhere, no Project of the person's is put in
/// its place, and the same call goes on from there once the folder can be made.
pub fn settle_home(store: &Store, id: &AssistantId) -> Result<bool, Fault> {
    let one = store.read().get(id).cloned().ok_or_else(|| Fault::Unknown(id.clone()))?;
    if !may_settle_home(&one) {
        return Ok(false);
    }
    let home = store.home_of(id, &one.name);
    crate::atomic_file::make_private_folders(&home).map_err(|error| Fault::Home(crate::io_words::why_at(&home, &error)))?;
    allow(store, id, &home)?;
    Ok(true)
}

/// The revision of the assistant `id` now: what the next step of a change is made from, for every step moves it.
fn revision_of(snapshot: &Snapshot, id: &AssistantId, was: u64) -> u64 {
    snapshot.get(id).map_or(was, |one| one.revision)
}

/// The changes that `fields` makes to the assistant `id`, opened at `seen`: the name, the role and the agents, then the Projects that were taken back and the ones that were added. Whose it is
/// does not change: a Project's own assistant keeps its Project, and a personal one stays personal.
fn change(snapshot: &mut Snapshot, id: &AssistantId, seen: u64, fields: &Fields, now: u64) -> Result<(), Fault> {
    let before = snapshot.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?.clone();
    if !before.is_active() {
        return Err(Fault::Archived(id.clone()));
    }
    if before.revision != seen {
        return Err(Fault::Stale { revision: before.revision });
    }
    if Reach::of(&before.scope) != fields.reach {
        return Err(Fault::Scope("whose an assistant is cannot be changed: make another one"));
    }
    let (talks, works) = fields.seats();
    // The folders are looked at first, before anything is changed: one that is gone refuses the whole sheet.
    let wanted = fields.grants(&before.host, now)?;
    let name = names::clean(&fields.name).map_err(Fault::Name)?;
    let mut at = seen;
    if name != before.name {
        snapshot.rename(id, &name, at, now)?;
        at = revision_of(snapshot, id, at);
    }
    snapshot.edit(id, Edit { role: Some(fields.role.clone()), talks: Some(talks), works: Some(works) }, at, now)?;
    at = revision_of(snapshot, id, at);
    if !before.host.is_empty() && before.scope.project().is_some_and(|id| &wanted[0].project != id) {
        return Err(Fault::Scope("a Project's assistant keeps its Project"));
    }
    if before.scope == Scope::Personal {
        for have in &before.allowed {
            // Its folder of its own is no Project that the sheet shows or the person named: a change of the Projects leaves it, and with it what is tied to it.
            if before.host.is_empty() && is_home(&have.root) {
                continue;
            }
            if !wanted.iter().any(|want| want.project == have.project) {
                snapshot.revoke(id, at, &have.project, now)?;
                at = revision_of(snapshot, id, at);
            }
        }
        for want in wanted {
            if !before.allowed.iter().any(|have| have.project == want.project) {
                snapshot.grant(id, at, want, now)?;
                at = revision_of(snapshot, id, at);
            }
        }
    }
    Ok(())
}

/// What saving the sheet would do to what the assistant already has, for the sheet to say before it is saved. Nothing in the Threads that were already had is ever deleted: what is said
/// stays where the agent keeps it, and what ends is the tie between the assistant and the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Consequence {
    /// It has another name: the old one is kept for it, so that no other assistant of its scope is given it by chance.
    Renamed { was: String },
    /// Another agent has the part: the conversations of the old agent stay where it keeps them and are not carried to the new one, which begins its own.
    NewAgent { part: Part, was: String, now: String, conversations: usize },
    /// A Project is taken back: it may not be used there from now on, and its conversation there ends as a tie (what was said stays).
    TakenBack { root: String, conversations: usize },
    /// A Project is allowed: it may be used there from now on.
    Allowed { root: String },
}

/// The conversations that the assistant has in use for `part`, and in `project` where that is said: the ones that were begun and that the agent named.
fn conversations(one: &Assistant, part: Option<Part>, project: Option<&super::id::ProjectId>) -> usize {
    one.bindings
        .iter()
        .filter(|binding| binding.is_active() && binding.conversation.is_some() && part.is_none_or(|part| binding.part == part) && project.is_none_or(|project| &binding.project == project))
        .count()
}

/// What `fields` would change for the assistant that `form` is for. None for a new assistant, and none for what the sheet says that is so already.
pub fn consequences(snapshot: &Snapshot, form: &Form, fields: &Fields) -> Vec<Consequence> {
    let Form::Edit { id, .. } = form else { return Vec::new() };
    let Some(one) = snapshot.get(id) else { return Vec::new() };
    consequences_on_computer(snapshot, form, fields, &one.host)
}

pub fn consequences_on_computer(snapshot: &Snapshot, form: &Form, fields: &Fields, host: &str) -> Vec<Consequence> {
    let Form::Edit { id, .. } = form else { return Vec::new() };
    let Some(one) = snapshot.get(id) else { return Vec::new() };
    let mut said = Vec::new();
    if names::clean(&fields.name).is_ok_and(|name| name != one.name) {
        said.push(Consequence::Renamed { was: one.name.clone() });
    }
    let (talks, works) = fields.seats();
    let explicit_work = one.works.is_some() || works.is_some();
    let now = [(Part::Talks, talks.agent), (Part::Works, works.map_or_else(|| fields.agent.trim().to_string(), |seat| seat.agent))];
    for (part, agent) in now {
        // The work is said only where it has an agent of its own, or has conversations: it is the agent that talks otherwise, and that is said once.
        if part == Part::Works && !explicit_work && conversations(one, Some(part), None) == 0 {
            continue;
        }
        let was = one.seat_for(part).agent.clone();
        if agent != was && !agent.is_empty() {
            let named = |key: &str| crate::vendors::by_key(key).map_or_else(|| key.to_string(), |id| id.spec().display_name.to_string());
            said.push(Consequence::NewAgent { part, was: named(&was), now: named(&agent), conversations: conversations(one, Some(part), None) });
        }
    }
    if one.scope == Scope::Personal {
        let wanted = if host.is_empty() {
            fields.folders.iter().filter_map(|folder| boundary::grant("", folder, 0).ok()).collect()
        } else { fields.grants(host, 0).unwrap_or_default() };
        for have in one.allowed.iter().filter(|have| !is_home(&have.root)) {
            if !wanted.iter().any(|want| want.project == have.project) {
                said.push(Consequence::TakenBack { root: have.root.clone(), conversations: conversations(one, None, Some(&have.project)) });
            }
        }
        for want in &wanted {
            if !one.allowed.iter().any(|have| have.project == want.project) {
                said.push(Consequence::Allowed { root: want.root.clone() });
            }
        }
    }
    said
}

#[cfg(test)]
mod draft_tests {
    use super::*;

    #[test]
    fn switch_computer_replaces_grants_atomically_and_preserves_revision_checks() {
        use super::super::fixtures::{place, store_at};
        let store = store_at(&place("sheet-switch"));
        let mut fields = Fields::empty(Reach::Personal, None);
        fields.name = "Cedar".into();
        fields.agent = "claude".into();
        let id = save_for_open(&store, &Form::New, &fields, "").unwrap();
        let current = || store.read().get(&id).unwrap().clone();
        let edit = || Form::Edit { id: id.clone(), seen: current().revision };
        let local = current();
        assert!(is_home(&local.allowed[0].root));
        let original = edit();
        for path in ["/", "/srv//a", "relative", "/tmp/..", "/a/.", "/srv/a/", "/a\nb", "/a\\b"] {
            fields.folders = vec![path.into()];
            assert!(save_on_computer(&store, &original, &fields, "Lab", |_, _| Ok(())).is_err());
            assert_eq!(current(), local);
        }
        fields.folders = vec!["/srv/remote only".into()];
        save_on_computer(&store, &original, &fields, "Lab", |_, _| Ok(())).unwrap();
        let remote = current();
        assert_eq!(remote.host, "Lab");
        assert_eq!(remote.allowed.len(), 1);
        assert!(remote.allowed[0].folder.is_none());
        assert_eq!(remote.allowed[0].project, super::super::id::ProjectId::of("Lab", &fields.folders[0]));
        assert!(remote.last_withdrawal().is_some());
        fields.folders.clear();
        assert!(matches!(save_on_computer(&store, &original, &fields, "", |_, _| Ok(())), Err(Fault::Stale { .. })));
        save_on_computer(&store, &edit(), &fields, "", |_, _| Ok(())).unwrap();
        assert_eq!(current().host, "");
        assert_eq!(current().allowed.len(), 1);
        assert!(is_home(&current().allowed[0].root));
    }

    #[test]
    fn a_remote_project_cannot_move_or_gain_another_grant() {
        use super::super::fixtures::{place, store_at};
        let store = store_at(&place("sheet-fixed"));
        let mut fields = Fields::empty(Reach::Project, Some("/srv/work".into()));
        fields.name = "Cedar".into();
        fields.agent = "claude".into();
        let id = save_on_computer(&store, &Form::New, &fields, "Lab", |_, _| Ok(())).unwrap();
        let before = store.read().get(&id).unwrap().clone();
        let edit = Form::Edit { id: id.clone(), seen: before.revision };
        assert!(save_on_computer(&store, &edit, &fields, "West", |_, _| Ok(())).is_err());
        fields.folders.push("/srv/other".into());
        assert!(save_on_computer(&store, &edit, &fields, "Lab", |_, _| Ok(())).is_err());
        fields.folders.remove(0);
        assert!(save_on_computer(&store, &edit, &fields, "Lab", |_, _| Ok(())).is_err());
        assert_eq!(store.read().get(&id), Some(&before));
    }

    #[test]
    fn edit_both_seats_and_reject_a_concurrent_draft() {
        use super::super::fixtures::{place, store_at};
        let file = place("bot-seats");
        let store = store_at(&file);
        let mut fields = Fields::empty(Reach::Personal, None);
        fields.name = "Fern".into();
        fields.agent = "codex".into();
        let id = save(&store, &Form::New, &fields, "").unwrap();
        let edit = || Form::Edit { id: id.clone(), seen: store.read().get(&id).unwrap().revision };
        let stale = edit();
        fields.role = "Review changes ".into();
        fields.conversation_rules = "Explain risks".into();
        fields.agent = "claude".into();
        fields.model = "chat/private".into();
        fields.works_agent = "codex".into();
        fields.works_model = "work/custom".into();
        save(&store, &stale, &fields, "").unwrap();
        assert!(fields.matches_saved(store_at(&file).read().get(&id).unwrap()));
        fields.works_agent.clear();
        assert!(matches!(save(&store, &stale, &fields, ""), Err(Fault::Stale { .. })));
        assert!(!fields.matches_saved(store.read().get(&id).unwrap()));
        save(&store, &edit(), &fields, "").unwrap();
        assert!(fields.matches_saved(store.read().get(&id).unwrap()));
        fields.works_model.clear();
        save(&store, &edit(), &fields, "").unwrap();
        assert!(store.read().get(&id).unwrap().works.is_none());
    }

    #[test]
    fn a_failed_home_leaves_create_and_edit_unpublished_and_the_original_form_can_retry() {
        use super::super::fixtures::{place, store_at};
        let file = place("sheet-home-transaction");
        let store = store_at(&file);
        let mut fields = Fields::empty(Reach::Personal, None);
        fields.name = "Juniper".into();
        fields.agent = "codex".into();
        fields.works_agent = "claude".into();
        fields.works_model = "review/local".into();
        let project = crate::testkit::scratch::fresh_project("alternate");
        let mut other = fields.clone();
        other.name = "Willow".into();
        other.folders.push(project);
        let other_id = save_for_open(&store, &Form::New, &other, "").unwrap();
        let original = store.read().get(&other_id).unwrap().clone();
        let homes = store.home_of(&other_id, &other.name).parent().unwrap().parent().unwrap().to_owned();
        std::fs::write(&homes, b"blocked").unwrap();
        let before = std::fs::read(&file).unwrap();
        assert!(matches!(save_for_open(&store, &Form::New, &fields, ""), Err(Fault::Home(_))));
        assert_eq!(std::fs::read(&file).unwrap(), before);
        let edit = Form::Edit { id: other_id.clone(), seen: original.revision };
        other.folders.clear();
        other.role = "Review".into();
        other.agent = "claude".into();
        other.works_agent.clear();
        other.works_model.clear();
        assert!(matches!(save_for_open(&store, &edit, &other, ""), Err(Fault::Home(_))));
        assert_eq!(std::fs::read(&file).unwrap(), before);
        std::fs::remove_file(homes).unwrap();
        let id = save_for_open(&store, &Form::New, &fields, "").unwrap();
        assert_eq!(Fields::of(store.read().get(&id).unwrap()), fields);
        assert_eq!(store.read().get(&other_id).unwrap().allowed, original.allowed);
        save_for_open(&store, &edit, &other, "").unwrap();
        let saved = store.read();
        assert_eq!(Fields::of(saved.get(&other_id).unwrap()), other);
        assert_eq!(Fields::of(saved.get(&id).unwrap()), fields);
        let home = |id| saved.get(id).unwrap().allowed[0].root.clone();
        let mut foreign = other.clone();
        foreign.folders.push(PathBuf::from(home(&id)));
        let current = Form::Edit { id: other_id.clone(), seen: saved.get(&other_id).unwrap().revision };
        assert!(matches!(save_for_open(&store, &current, &foreign, ""), Err(Fault::Place(_))));
        assert_eq!(store.read().get(&other_id).unwrap().allowed, saved.get(&other_id).unwrap().allowed);
        assert_ne!(home(&id), home(&other_id));
        assert_eq!(saved.active().count(), 2);
    }

    #[test]
    fn a_retry_after_a_partial_save_cannot_overwrite_another_windows_advanced_options() {
        use super::super::fixtures::{place, store_at};
        let store = store_at(&place("sheet-concurrent-retry"));
        let mut fields = Fields::empty(Reach::Personal, None);
        fields.name = "Robin".into();
        fields.agent = "claude".into();
        fields.conversation_rules = "first".into();
        let (id, seen) = save_revision(&store, &Form::New, &fields, "").unwrap();
        let retry = Form::Edit { id: id.clone(), seen };
        fields.conversation_rules = "second".into();
        fields.works_agent = "codex".into();
        fields.works_model = "custom/work".into();
        let (_, revision) = save_revision(&store, &retry, &fields, "").unwrap();
        assert!(revision > seen);
        let mut older = fields.clone();
        older.works_model.clear();
        assert!(matches!(save_revision(&store, &retry, &older, ""), Err(Fault::Stale { .. })));
        let saved = store.read();
        let one = saved.get(&id).unwrap();
        assert_eq!(one.revision, revision);
        assert_eq!(Fields::of(one), fields);
        assert_eq!(saved.active().count(), 1);
    }

    #[test]
    fn recovery_preserves_the_single_seat_and_does_not_carry_work_between_forms() {
        let mut first = Fields::empty(Reach::Personal, None);
        first.agent = "a".into();
        first.model = "custom".into();
        first.conversation_rules = "x".repeat(601);
        assert_eq!(first.invalid_text(), Some(InvalidText::Rules));
        first.conversation_rules.clear();
        first.role = "x".repeat(121);
        assert_eq!(first.invalid_text(), Some(InvalidText::Role));
        first.role.clear();
        first.works_model = "x".repeat(121);
        assert_eq!(first.invalid_text(), Some(InvalidText::WorkModel));
        first.works_model.clear();
        assert_eq!(first.invalid_text(), None);
        assert!(first.seats().1.is_none());
        first.works_model = "worker".into();
        assert_eq!(first.seats().1.unwrap().agent, "a");
        let mut second = Fields::empty(Reach::Personal, None);
        second.agent = "b".into();
        assert_eq!(second.seats().1, None);
        assert!(second.folders.is_empty());
        assert_eq!(first.seats().1.unwrap().model.as_deref(), Some("worker"));
    }
}
