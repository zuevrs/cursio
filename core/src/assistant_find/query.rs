//! What is typed after the prefix of the tasks: words, and filters that limit the look to some assistants or some Projects.
//!
//! - `@Name` limits it to the assistants that have that name now (`@"Code Reviewer"` where it has a space), or to the one that has an id typed whole (`@asst-…`). A name that nobody has is not
//!   dropped: the look finds nothing and says so, for a filter that vanished would show more than was asked for.
//! - `#name` limits it to the tasks about a Project of that folder's name, or about the Project that has the id typed whole (`#proj-…`). Two Projects of one name are both meant.
//! - Both together are both required; two of one kind are either. The rest is the words that are looked for. With none of them the tasks that the filters let through are listed, the newest first.
//!
//! A filter is made on ids: a name is only how a person points at them, now. An assistant that was renamed is the same assistant (its id is what a filter has), and a name that it had once goes to
//! nobody (`Mention::Renamed`, said so). Nothing in what is typed is looked up anywhere but the assistants as they were read for this look.

use crate::task_find::hit::Said;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::names;
use crate::assistants::snapshot::Snapshot;
use crate::session_index::Words;
use std::collections::BTreeSet;
use std::path::Path;

/// Which of a kind of thing a look is limited to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Only<T: Ord> {
    /// No filter was typed: every one that may be looked at.
    Any,
    /// Only these, and none where the set is empty (a filter that named nothing lets nothing through).
    Of(BTreeSet<T>),
}

impl<T: Ord> Only<T> {
    pub fn admits(&self, one: &T) -> bool {
        match self {
            Only::Any => true,
            Only::Of(set) => set.contains(one),
        }
    }

    fn add(&mut self, more: impl IntoIterator<Item = T>) {
        match self {
            Only::Any => *self = Only::Of(more.into_iter().collect()),
            Only::Of(set) => set.extend(more),
        }
    }

    /// Whether a filter was typed.
    #[cfg(any(test, test_support))]
    pub fn is_set(&self) -> bool {
        matches!(self, Only::Of(_))
    }
}

/// What was typed, made ready to look by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// The words that are looked for, none where there are none worth looking for.
    pub words: Option<Words>,
    pub assistants: Only<AssistantId>,
    pub projects: Only<ProjectId>,
    /// What to say where the look finds nothing, because of what was typed.
    pub said: Said,
}

/// A piece of what was typed.
enum Piece {
    Word(String),
    /// A name after `@` or `#`, as it was typed.
    Assistant(String),
    Project(String),
}

/// The pieces of `typed`: a word, a name after `@`, a name after `#`. A name has no space in it, or is in double quotes (`@"Code Reviewer"`).
fn pieces(typed: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = typed.trim_start();
    while let Some(mark) = rest.chars().next() {
        let named = |name: String| if mark == '@' { Piece::Assistant(name) } else { Piece::Project(name) };
        if matches!(mark, '@' | '#') && rest[1..].starts_with('"') {
            let inner = &rest[2..];
            let (name, tail) = match inner.find('"') {
                Some(end) => (&inner[..end], &inner[end + 1..]),
                None => (inner, ""),
            };
            out.push(named(name.trim().to_string()));
            rest = tail.trim_start();
            continue;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        if matches!(mark, '@' | '#') && word.len() > 1 {
            out.push(named(word[1..].to_string()));
        } else {
            out.push(Piece::Word(word.to_string()));
        }
        rest = tail.trim_start();
    }
    out
}

/// What a typed assistant came to.
enum Named {
    Ids(Vec<AssistantId>),
    Renamed(Vec<String>),
    Nobody,
}

/// The assistants in use that `typed` points at: the one with that id, else those that have that whole name (two of a name are both meant), else none where it is a name that was given up, else those
/// whose name begins so (a search only reads, so a beginning is a way to narrow it, which a mention that sends work never takes for a choice).
fn assistants_named(people: &Snapshot, typed: &str) -> Named {
    if let Some(id) = AssistantId::parse(typed.trim()) {
        return if people.get(&id).is_some_and(|one| one.is_active()) { Named::Ids(vec![id]) } else { Named::Nobody };
    }
    let key = names::typed_key(typed);
    if key.is_empty() {
        return Named::Nobody;
    }
    let ids = |keep: &dyn Fn(&str) -> bool| -> Vec<AssistantId> { people.active().filter(|one| keep(&names::key(&one.name))).map(|one| one.id.clone()).collect() };
    let whole = ids(&|name| name == key);
    if !whole.is_empty() {
        return Named::Ids(whole);
    }
    // A name that an assistant gave up goes to nobody (`assistants::naming`): not to the assistant that has it now, and not to one that only begins so.
    let once: Vec<String> = people.active().filter(|one| one.former_names.iter().any(|old| names::key(old) == key)).map(|one| one.name.clone()).collect();
    if !once.is_empty() {
        return Named::Renamed(once);
    }
    let begins = ids(&|name| name.starts_with(&key));
    if begins.is_empty() { Named::Nobody } else { Named::Ids(begins) }
}

/// The Projects that some assistant in use is allowed in, each once, with the name of its folder.
fn projects_of(people: &Snapshot) -> Vec<(ProjectId, String)> {
    let mut seen = BTreeSet::new();
    let mut projects = Vec::new();
    for allowed in people.active().flat_map(|one| one.allowed.iter()) {
        let name = Path::new(&allowed.root).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if seen.insert(allowed.project.clone()) {
            projects.push((allowed.project.clone(), name));
        }
    }
    projects
}

/// The Projects that `typed` points at: the one with that id, else those whose folder has that whole name, else those whose folder's name begins so.
fn projects_named(people: &Snapshot, typed: &str) -> Vec<ProjectId> {
    let all = projects_of(people);
    if let Some(id) = ProjectId::parse(typed.trim()) {
        return all.into_iter().filter(|(project, _)| *project == id).map(|(project, _)| project).collect();
    }
    let key = names::typed_key(typed);
    if key.is_empty() {
        return Vec::new();
    }
    let by = |keep: &dyn Fn(&str) -> bool| -> Vec<ProjectId> { all.iter().filter(|(_, name)| keep(&names::key(name))).map(|(project, _)| project.clone()).collect() };
    let whole = by(&|name| name == key);
    if whole.is_empty() { by(&|name| name.starts_with(&key)) } else { whole }
}

impl Query {
    /// What `typed` asks for, with the names in it found among the assistants of `people`.
    pub fn parse(typed: &str, people: &Snapshot) -> Query {
        let mut query = Query { words: None, assistants: Only::Any, projects: Only::Any, said: Said::Nothing };
        let mut text = String::new();
        for piece in pieces(typed) {
            match piece {
                Piece::Word(word) => {
                    text.push_str(&word);
                    text.push(' ');
                }
                Piece::Assistant(name) => match assistants_named(people, &name) {
                    Named::Ids(ids) => query.assistants.add(ids),
                    Named::Renamed(now) => {
                        query.assistants.add(Vec::new());
                        if query.said == Said::Nothing {
                            query.said = Said::Renamed { was: name, now };
                        }
                    }
                    Named::Nobody => {
                        query.assistants.add(Vec::new());
                        if query.said == Said::Nothing {
                            query.said = Said::NoSuchAssistant(name);
                        }
                    }
                },
                Piece::Project(name) => {
                    let ids = projects_named(people, &name);
                    if ids.is_empty() && query.said == Said::Nothing {
                        query.said = Said::NoSuchProject(name);
                    }
                    query.projects.add(ids);
                }
            }
        }
        query.words = Words::parse(&text);
        if query.words.is_none() && !text.trim().is_empty() && query.said == Said::Nothing {
            query.said = Said::TooShort;
        }
        query
    }

    /// Whether there is anything to look by: words or a filter. Without either the newest tasks are listed.
    #[cfg(any(test, test_support))]
    pub fn is_open(&self) -> bool {
        self.words.is_none() && !self.assistants.is_set() && !self.projects.is_set()
    }
}
