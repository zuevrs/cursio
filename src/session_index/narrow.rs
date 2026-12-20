//! What a person may narrow the words of the Threads to (project, agent, author, period, archive), and what this window may look through at all (its accounts, its projects).
//! There is no window here: the caller gives the facts that only a window knows (the folders of the projects, the account that is in use, which Threads the person put away)
//! and the index asks them of one Thread at a time, only of those that say the words, so that a narrowing costs nothing for the Threads that the words had passed over.
//!
//! The rule of an unknown fact: a message whose line has no time that reads has no time (`Said::at`), and is never given one. A period asks the time of the message; where there is none,
//! the Thread's own time decides whether the message can be inside the period at all, and a hit says its time is not known (`Hit::said_at`).

use super::{Hit, Record, Who};
use crate::os_fs::{Held, Places, is_within, same_place};
use crate::sessions::Product;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How far back a message may be said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    Any,
    Day,
    Week,
    Month,
    Year,
}

impl Period {
    /// The periods in the order that the chip goes through them.
    pub const RING: [Period; 5] = [Period::Any, Period::Day, Period::Week, Period::Month, Period::Year];

    /// How many seconds it reaches back; none for any time.
    pub fn span(self) -> Option<u64> {
        const DAY: u64 = 86_400;
        match self {
            Period::Any => None,
            Period::Day => Some(DAY),
            Period::Week => Some(7 * DAY),
            Period::Month => Some(30 * DAY),
            Period::Year => Some(365 * DAY),
        }
    }

    /// The period after this one in the ring, and the one before it.
    pub fn step(self, forward: bool) -> Period {
        let at = Period::RING.iter().position(|period| *period == self).unwrap_or(0);
        let len = Period::RING.len();
        Period::RING[if forward { (at + 1) % len } else { (at + len - 1) % len }]
    }
}

/// What is asked of the Threads that a person put away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Archive {
    /// Those put away and the others alike: what the search always did.
    #[default]
    Included,
    /// Only those that are not put away.
    Hidden,
    /// Only those that are put away.
    Only,
}

impl Archive {
    pub const RING: [Archive; 3] = [Archive::Included, Archive::Hidden, Archive::Only];

    pub fn step(self, forward: bool) -> Archive {
        let at = Archive::RING.iter().position(|archive| *archive == self).unwrap_or(0);
        let len = Archive::RING.len();
        Archive::RING[if forward { (at + 1) % len } else { (at + len - 1) % len }]
    }
}

/// What the words are narrowed to. Each is its own question and they are all asked: a Thread is a hit when it says the words in a message that every one of them lets through.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Narrowing {
    /// The project (by its folder, as `Scope::project_of` files a Thread) that the Thread is in.
    pub project: Option<PathBuf>,
    /// The agent whose Thread it is.
    pub agent: Option<Product>,
    /// Who said the message: the person, or the agent.
    pub author: Option<Who>,
    /// How long ago the message was said.
    pub period: Period,
    pub archive: Archive,
}

impl Narrowing {
    /// Nothing is asked: the search as it always was.
    pub fn is_open(&self) -> bool {
        *self == Narrowing::default()
    }

    /// Whether it asks something of single messages (who said one, when), which a Thread cannot be settled for by the words it holds without a look at its messages.
    pub(super) fn by_message(&self) -> bool {
        self.author.is_some() || self.period != Period::Any
    }

    /// Whether a message of a Thread that was last written to at `thread` seconds, said by `who` at `said` (none where its line has no time that reads), is one that the author and
    /// the period let through, at `now` seconds. A message that has no time of its own is judged by the Thread's: a Thread that was last written to before the period began has no
    /// message inside it, and where the Thread was written to inside it the message may be.
    pub(super) fn lets_through(&self, who: Who, said: Option<u64>, thread: u64, now: u64) -> bool {
        if self.author.is_some_and(|author| author != who) {
            return false;
        }
        match self.period.span() {
            None => true,
            Some(span) => said.unwrap_or(thread) >= now.saturating_sub(span),
        }
    }
}

/// What this window may look through, and how it files what it finds. The default is no limit at all: what the tests and a server with no window have.
#[derive(Clone, Default)]
pub struct Scope {
    /// Where the Threads of each agent are kept for the account that is in use. A Thread that is kept anywhere else is of another account and is not looked through, whatever the index
    /// still holds of an account that was used before. Empty: no account is named, and none is left out.
    pub accounts: Vec<(Product, PathBuf)>,
    /// The projects, each by its folder, with every place that its Threads may say they were in (its folder, its copies): a Thread is filed under the project whose place holds its folder
    /// (the deepest place, where a project is kept inside another), and under its own folder where none does.
    pub projects: Vec<(PathBuf, Vec<PathBuf>)>,
    /// Only the Threads in a place of a project are looked through, and those that Cursio began (`begun`, by agent and id): what the lists of sessions are made of.
    pub fenced: bool,
    pub begun: HashSet<(String, String)>,
    /// Whether the person put the Thread away and its agent has not written to it since: the agent, the id and when the Thread was last written to, in seconds. None: nothing is put away.
    pub archived: Option<Arc<dyn Fn(Product, &str, u64) -> bool + Send + Sync>>,
    /// The time that a period reaches back from, in seconds after 1970. Zero asks the clock.
    pub now: u64,
}

impl std::fmt::Debug for Scope {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Scope").field("accounts", &self.accounts.len()).field("projects", &self.projects.len()).field("fenced", &self.fenced).finish_non_exhaustive()
    }
}

impl Scope {
    /// The project that holds the folder, as the folder of the project: the project whose deepest place holds it, else the folder itself. A place holds a folder by the words of the system
    /// (`os_fs::is_within`), as the lists took the Thread in (`sessions::scope::Wanted`): on Windows `C:\Work\App`, `c:/work/app\` and `\\?\C:\Work\App` are one place, and on a Unix it is `starts_with`.
    /// This asks each place in turn; a search asks the table that `reading` makes (`Reading::project_of`), which says the same and is what the tests hold to this.
    #[cfg(test)]
    pub fn project_of(&self, cwd: &str) -> PathBuf {
        let folder = Path::new(cwd);
        let mut best: Option<(usize, &Path)> = None;
        for (root, places) in &self.projects {
            for place in places {
                if is_within(folder, place) {
                    let depth = place.components().count();
                    if best.is_none_or(|(deepest, _)| depth > deepest) {
                        best = Some((depth, root));
                    }
                }
            }
        }
        best.map_or_else(|| folder.to_path_buf(), |(_, root)| root.to_path_buf())
    }

    fn in_a_place(&self, cwd: &str) -> bool {
        let folder = Path::new(cwd);
        let mut places = self.projects.iter().flat_map(|(_, places)| places.iter());
        places.clone().any(|place| folder.starts_with(place)) || (cfg!(windows) && places.any(|place| is_within(folder, place)))
    }

    /// Whether the Thread may be looked through here: its file is kept where the account in use keeps its own, and, where the lists are fenced, its folder is a place of a project or
    /// Cursio began it. A place is asked as it was written first (`Path::starts_with`, which is quick) and by the words of the system (`os_fs::is_within`, which writes both paths out in small
    /// letters and costs far more) only where none holds the folder as it was written: the Threads that the lists took in lie where the lists wrote them, and are the most of what is asked.
    pub fn allows(&self, record: &Record) -> bool {
        self.kept_here(record) && (!self.fenced || self.in_a_place(&record.cwd) || self.begun.contains(&(record.product.key().to_string(), record.id.clone())))
    }

    /// Whether the Thread's file is kept where the account in use keeps its own: where no account is named, every Thread is.
    fn kept_here(&self, record: &Record) -> bool {
        self.accounts.is_empty() || self.accounts.iter().any(|(product, home)| *product == record.product && kept_in(&record.file, home))
    }

    /// The places of the projects written out for one search over many Threads (see `Reading`).
    pub(super) fn reading(&self) -> Reading<'_> {
        let mut flat: Vec<&Path> = Vec::new();
        let mut owners = Vec::new();
        for (project, (_, places)) in self.projects.iter().enumerate() {
            for place in places {
                flat.push(place);
                owners.push(project);
            }
        }
        Reading { scope: self, places: Places::new(flat), owners, asked: RefCell::new(HashMap::new()) }
    }

    /// Whether the person put the Thread away and its agent has not written to it since.
    pub fn is_archived(&self, record: &Record) -> bool {
        self.archived.as_ref().is_some_and(|archived| archived(record.product, &record.id, record.at))
    }

    /// Whether a hit that was found earlier is still one that this scope lets through (the account may have changed, or the project been taken out of the lists, since).
    pub fn lets(&self, hit: &Hit) -> bool {
        let at_home = self.accounts.is_empty() || self.accounts.iter().any(|(product, home)| *product == hit.product && kept_in(&hit.file, home));
        at_home && self.lets_apart_from_the_account(hit)
    }

    /// `lets` without the account: the Thread is asked of the projects of the lists only. It is for a hit whose account was judged just now by something newer than this scope, which knows the
    /// accounts as they were when the Threads were last read, and would turn away a Thread of the account in use now when the account has moved and come back since.
    pub fn lets_apart_from_the_account(&self, hit: &Hit) -> bool {
        !self.fenced || self.in_a_place(&hit.cwd) || self.begun.contains(&(hit.product.key().to_string(), hit.id.clone()))
    }
}

/// What a `Scope` asks of the places of its projects, made ready for one search over many Threads: the places are written out once (`os_fs::Places`), and a folder that many Threads were in is asked once,
/// where `Scope::allows` and `Scope::project_of` ask every place in turn for every Thread, which on Windows is two keys for each place (a search over three thousand Threads against a hundred and twenty places
/// made some four hundred thousand of them for each letter that was typed). The answers are theirs, to the letter (`reading_tests`).
pub(super) struct Reading<'a> {
    scope: &'a Scope,
    places: Places,
    /// The project (its number in `Scope::projects`) that each place of `places` is a place of.
    owners: Vec<usize>,
    /// What the places said of each folder that was asked, by the folder as the Thread wrote it.
    asked: RefCell<HashMap<Box<str>, Held>>,
}

impl Reading<'_> {
    fn held(&self, cwd: &str) -> Held {
        if let Some(held) = self.asked.borrow().get(cwd) {
            return *held;
        }
        let held = self.places.ask(Path::new(cwd));
        self.asked.borrow_mut().insert(cwd.into(), held);
        held
    }

    /// `Scope::allows`.
    pub(super) fn allows(&self, record: &Record) -> bool {
        let scope = self.scope;
        scope.kept_here(record) && (!scope.fenced || self.held(&record.cwd).anywhere || scope.begun.contains(&(record.product.key().to_string(), record.id.clone())))
    }

    /// `Scope::project_of`.
    pub(super) fn project_of(&self, cwd: &str) -> PathBuf {
        match self.held(cwd).deepest {
            Some(at) => self.scope.projects[self.owners[at]].0.clone(),
            None => Path::new(cwd).to_path_buf(),
        }
    }
}

/// Whether `file` lies in the folder `home` of an account, as written, or by the words of the system (`os_fs::is_within`: on Windows the case of the letters, `/` for `\` and the `\\?\` in front are no
/// other place). The quick test comes first, for it is asked of every Thread that says the words.
fn kept_in(file: &Path, home: &Path) -> bool {
    file.starts_with(home) || (cfg!(windows) && is_within(file, home))
}

/// What the Threads that say the words are filed under, for the chips that offer the values: each value that some Thread has, with how many Threads have it, the most first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facets {
    /// By the project's folder. Counted with every narrowing but the project's own, so that the project that is chosen can be changed for another one without being taken off first.
    pub projects: Vec<(PathBuf, usize)>,
    /// By agent, counted likewise without the agent's own narrowing.
    pub agents: Vec<(Product, usize)>,
}

/// Which of `keys` is the project that the person chose: none where nothing was chosen, and `Some(None)` where what was chosen is no project that any Thread says the words in. A project is
/// told by its place (`os_fs::same_place`), and not by how the Thread that came first wrote it: on Windows the folder that one agent wrote as `C:\Work\App` another wrote as `c:\work\app`, and
/// the chip that was chosen on the one is the project of the other. The keys were filed by the same words (`session_index::search_asked_counted`), so at most one is the place.
pub(super) fn chosen_at(keys: &[PathBuf], narrowing: &Narrowing) -> Option<Option<usize>> {
    narrowing.project.as_ref().map(|chosen| keys.iter().position(|key| same_place(chosen, key)))
}

/// The counts of the Threads of the list, by project and by agent, each without the narrowing on its own: `candidates` are (project, agent) of every Thread that passed the rest.
pub(super) fn facets_of(candidates: &[(usize, Product)], keys: &[PathBuf], narrowing: &Narrowing) -> Facets {
    let mut by_project: HashMap<usize, usize> = HashMap::new();
    let mut by_agent: HashMap<&'static str, (Product, usize)> = HashMap::new();
    let chosen = chosen_at(keys, narrowing);
    for (project, product) in candidates {
        let project_ok = chosen.is_none_or(|chosen| chosen == Some(*project));
        let agent_ok = narrowing.agent.is_none_or(|chosen| chosen == *product);
        if agent_ok {
            *by_project.entry(*project).or_default() += 1;
        }
        if project_ok {
            by_agent.entry(product.key()).or_insert((*product, 0)).1 += 1;
        }
    }
    let mut projects: Vec<(PathBuf, usize)> = by_project.into_iter().map(|(at, count)| (keys[at].clone(), count)).collect();
    projects.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut agents: Vec<(Product, usize)> = by_agent.into_values().collect();
    agents.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.key().cmp(b.0.key())));
    Facets { projects, agents }
}
