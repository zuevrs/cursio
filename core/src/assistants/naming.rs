//! Finding an assistant by a name that a person typed, and changing a name, without ever giving the name of one assistant to another by chance.
//!
//! What is kept anywhere (a Thread, a task, a note of memory) is an id (`id`). A name is for a person to type and to read, and it is looked up as it is NOW, so:
//!
//! - A name belongs to one assistant in a scope: the person's own, or one Project's. The same word in two scopes is two names. Two names are one when their keys are (`names::key`): case, the
//!   accent written as one letter or as two, and runs of spaces do not tell them apart.
//! - A mention names an assistant by its whole name and by nothing less. The start of a name is for a list to choose from (`suggest`) and is never taken for a choice.
//! - Where a person can reach two assistants that have the word (their own and the Project's), the mention is `Several` and none is picked for them.
//! - A renamed assistant is the same assistant: its id, what it is tied to and what it may do stay. Its old name stays with it (`Assistant::former_names`, the last few), so that no other
//!   assistant of the scope is given the name by a new one until it lets go of it (`release_former_name`), and a typed old name says who is called what now (`Mention::Renamed`) and goes to
//!   nobody: not to the assistant that has the word now, and not to one that was made after.
//! - An archived assistant keeps its name for no one. Another may take it; the archived one then needs another name when it is brought back.
//!
//! Only the characters of a name are compared: a name written with a letter of another script that looks the same is another name. The window shows an assistant's agent and owner beside its name.

use super::id::AssistantId;
#[cfg(any(test, test_support))]
use super::id::ProjectId;
use super::names;
#[cfg(any(test, test_support))]
use super::record::Assistant;
use super::record::Scope;
use super::snapshot::Snapshot;
use super::Fault;

/// The most former names that one assistant keeps. When there are more, the oldest is let go.
pub const MOST_FORMER_NAMES: usize = 8;

/// Where words are typed: the assistants that can be meant there are the person's own and those of the Project that the words are typed in.
#[cfg(any(test, test_support))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context<'a> {
    /// The Project that the words are typed in, none where no Project is open (the person's own assistants only).
    pub project: Option<&'a ProjectId>,
}

#[cfg(any(test, test_support))]
impl Context<'_> {
    /// Whether `one` can be meant here: the person's own anywhere, a Project's own in that Project alone.
    fn sees(&self, one: &Assistant) -> bool {
        match &one.scope {
            Scope::Personal => true,
            Scope::Project { project } => self.project == Some(project),
        }
    }
}

/// What the words of a mention came to.
#[cfg(any(test, test_support))]
#[derive(Clone, Debug, PartialEq)]
pub enum Mention<'a> {
    /// One assistant has this name here.
    One(&'a Assistant),
    /// More than one has it where the person is (the person's own and the Project's own): none is taken for them, and they are told apart by what else they say of themselves.
    Several(Vec<&'a Assistant>),
    /// No assistant has the name now, and these had it once: they are called something else now, and nothing is sent to anyone on the old name.
    Renamed(Vec<&'a Assistant>),
    /// No assistant here has, or had, this name.
    Nobody,
}

impl Snapshot {
    /// The assistants in use that the person can reach from `at`, in the order they were made.
    #[cfg(any(test, test_support))]
    fn within(&self, at: Context<'_>) -> Vec<&Assistant> {
        self.assistants.iter().filter(|one| one.is_active() && at.sees(one)).collect()
    }

    /// What `typed` names from `at`: the assistant that has this whole name, those that have it, or what had it once.
    #[cfg(any(test, test_support))]
    pub fn mention(&self, typed: &str, at: Context<'_>) -> Mention<'_> {
        let key = names::typed_key(typed);
        if key.is_empty() {
            return Mention::Nobody;
        }
        let here = self.within(at);
        let mut named: Vec<&Assistant> = here.iter().copied().filter(|one| names::key(&one.name) == key).collect();
        if named.len() > 1 {
            return Mention::Several(named);
        }
        if let Some(one) = named.pop() {
            return Mention::One(one);
        }
        let once: Vec<&Assistant> = here.into_iter().filter(|one| one.former_names.iter().any(|old| names::key(old) == key)).collect();
        if once.is_empty() { Mention::Nobody } else { Mention::Renamed(once) }
    }

    /// The assistants that a person who has typed the start of a name may mean, for a list to choose from: those whose name begins so (typed the same way, so that case, the accent and spaces do not
    /// matter). A list is not a choice: nothing is sent to the first of it. An empty start lists them all.
    #[cfg(any(test, test_support))]
    pub fn suggest(&self, start: &str, at: Context<'_>) -> Vec<&Assistant> {
        let start = names::typed_key(start);
        self.within(at).into_iter().filter(|one| names::key(&one.name).starts_with(&start)).collect()
    }

    /// Whether the name may be given in `scope` to an assistant other than `except`: no other assistant in use there has it, and none has it among the names that it will not let go of.
    pub(super) fn name_is_free(&self, scope: &Scope, name: &str, except: Option<&AssistantId>) -> Result<(), Fault> {
        let key = names::key(name);
        let mut kept_by = None;
        for other in &self.assistants {
            if !other.is_active() || &other.scope != scope || Some(&other.id) == except {
                continue;
            }
            if names::key(&other.name) == key {
                return Err(Fault::NameTaken { by: other.id.clone() });
            }
            if kept_by.is_none() && other.former_names.iter().any(|old| names::key(old) == key) {
                kept_by = Some(other.id.clone());
            }
        }
        match kept_by {
            Some(by) => Err(Fault::NameWasUsed { by }),
            None => Ok(()),
        }
    }

    /// Gives the assistant `id`, as the caller saw it at revision `seen`, the name `raw`: the same assistant under another name. The old name goes to its former names. Nothing changes when the name is refused,
    /// when the assistant is archived or when it was changed since `seen`; a name that is the same name in other letters (a capital, an accent as two characters) is written as it is typed and leaves no former name.
    pub fn rename(&mut self, id: &AssistantId, raw: &str, seen: u64, now: u64) -> Result<(), Fault> {
        let name = names::clean(raw).map_err(Fault::Name)?;
        let (scope, current) = {
            let one = self.open_for_change(id, seen)?;
            (one.scope.clone(), one.name.clone())
        };
        if current == name {
            return Ok(());
        }
        let same_name = names::key(&current) == names::key(&name);
        if !same_name {
            self.name_is_free(&scope, &name, Some(id))?;
        }
        let key = names::key(&name);
        let one = self.open_for_change(id, seen)?;
        if !same_name {
            // A name that it is called again is no former name of it any more.
            one.former_names.retain(|old| names::key(old) != key);
            one.former_names.insert(0, current);
            one.former_names.truncate(MOST_FORMER_NAMES);
        }
        one.name = name;
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Lets the assistant `id` go of a name that it had before (typed any way that makes the same name), so that another assistant of its scope may be given it. What it does not hold changes nothing.
    #[cfg(any(test, test_support))]
    pub fn release_former_name(&mut self, id: &AssistantId, name: &str, now: u64) -> Result<(), Fault> {
        let key = names::typed_key(name);
        let one = self.assistants.iter_mut().find(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        let before = one.former_names.len();
        one.former_names.retain(|old| names::key(old) != key);
        if one.former_names.len() != before {
            one.revision += 1;
            one.changed = now;
        }
        Ok(())
    }
}
