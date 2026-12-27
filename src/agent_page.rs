//! What the page of ONE agent in Settings, Agents has to say, put together in one place so that the window only draws it: how the agent stands (the
//! six words of `welcome::stand`), its program (version and where it lies), what its own settings file says, how Cursio's status stands in it, what
//! it has of the seven kinds that Customize lists (by name, and where it has none, where to put one), and its earlier sessions in the project and where
//! they are kept.
//!
//! Nothing here knows of a window, and nothing here writes: every fact is read from files that already have a reader (`agent_sheet`,
//! `agents_health`, `customize`, `sessions`), so the page cannot say a thing that another place of the window denies. The facts that no file says (what
//! Check learned of the agent, whether its card knows its version not to work, whether Cursio still has a step to take) are what the window already knows
//! and hands in as `Known`; a test hands in its own and a home of its own (`Source::under`), so nothing of a real agent is read.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::agent_sheet::{self, Facts, FileFact, Places};
use crate::agents_health::{self, Found, Kind as Of};
use self::hearing::Hearing;
use crate::catalogue::State;
use crate::customize::{self, Scope};
use crate::sessions::{self, Product};
use crate::vendors::VendorId;
use crate::vendors::customize::{Base, Cell, Kind, Shape};
use crate::welcome::stand::Stand;

pub(crate) mod setup;
pub(crate) mod login;

/// The most earlier sessions of a project that are looked for: the count of the page stops here and says so.
pub const MOST_SESSIONS: usize = 100;

/// Where the files are read from, and the project they are read for: this person's own, or (in a test) a home that a test made.
#[derive(Clone, Debug)]
pub struct Source {
    /// The project that the tab works in: what an agent keeps in a project is counted from here, and so are the earlier sessions.
    pub project: PathBuf,
    /// A home that a test made, with each agent's folder under it. None is this person's own, as each agent's own environment says.
    #[cfg(test)]
    under: Option<PathBuf>,
}

impl Source {
    /// This person's own files, for the project of the tab. In a test the home is the one that the test made, or one that is not there, as for every sheet
    /// (`Places::here`): no test reads the files of the person who runs it.
    pub fn here(project: PathBuf) -> Source {
        Source {
            project,
            #[cfg(test)]
            under: Some(Places::here(VendorId::Claude).home),
        }
    }

    /// A home that a test made: the usual layout of each agent in it, and nothing of the real home.
    #[cfg(test)]
    pub fn under(home: &std::path::Path, project: &std::path::Path) -> Source {
        Source { project: project.to_path_buf(), under: Some(home.to_path_buf()) }
    }

    /// Where this agent keeps its files.
    fn places(&self, vendor: VendorId) -> Places {
        #[cfg(test)]
        if let Some(home) = &self.under {
            return Places::under(vendor, home);
        }
        Places::here(vendor)
    }

    /// Where Customize looks.
    fn world(&self) -> customize::World {
        #[cfg(test)]
        if let Some(home) = &self.under {
            return customize::World::under(home, Some(&self.project));
        }
        customize::World::current(Some(self.project.clone()))
    }

    /// Where the agents that keep sessions in files keep them.
    fn homes(&self) -> Option<sessions::Homes> {
        #[cfg(test)]
        if let Some(home) = &self.under {
            return Some(sessions::Homes::of(home, None, None, None, None));
        }
        sessions::Homes::here()
    }
}

/// What the window knows of how an agent stands that no file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// How its program stands: here or not, and what Check learned of it.
    pub state: State,
    /// Whether Cursio still has a step to take in it (Set up finishes what is not whole).
    pub step_left: bool,
    /// Whether the look at its program found a version that its card knows not to work.
    pub known_bad: bool,
}

impl Known {
    /// How the agent stands, in one of the six words: what the list shows as the dot of its mark and the head of its page as the word.
    pub fn stand(&self) -> Stand {
        let stand = Stand::of(&self.state, self.step_left);
        if self.known_bad { stand.when_known_bad() } else { stand }
    }
}

/// An agent's program, where it is on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The version that its own place says (never what the program prints: it is not run). None where nothing says.
    pub version: Option<String>,
    /// The folder it was found in, as a person writes it (`~/.local/bin`). None where the look at the folders found none and the window knows better
    /// (a program that only the person's own shell finds).
    pub place: Option<String>,
}

/// How Cursio's status stands in the agent, as the model of the agents' health says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub words: String,
    /// Whether something is wrong with it, and not only to be looked at.
    pub fault: bool,
    /// What Cursio hears of the agent, for the head of the page to say in a person's words (b5340).
    pub hears: Hears,
}

/// What Cursio hears of an agent: its hooks (or its extension) are what tell Cursio when the agent works or waits, so a person is told whether Cursio hears it, and not that `hooks` are `not installed`,
/// which is also the label of a line further down the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    /// None of it: nothing of Cursio's is in place, or what is in place is not trusted yet, so the agent says nothing that Cursio takes in.
    Not,
    /// Some of it: so many of so many are in place.
    Part,
    /// Another way (an older extension, a settings file that cannot be read, or nothing wrong): the words of the fact stand as they are.
    Other,
}

/// How what an agent has of one kind stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Cursio reads this kind of this agent: the names of what there is, one for each thing and in the order that Customize lists them, and how many there are
    /// (`count` is `names.len()`), which a count of none is true of. Where there are none, `add_in` is the place to put one, as a person writes it
    /// (`~/.codex/skills`), when the card has one.
    Reads { count: usize, names: Vec<String>, add_in: Option<String> },
    /// The agent has none of this kind, and the card's words say why.
    HasNone(&'static str),
    /// Cursio does not read this kind of this agent yet: no count is drawn, for a list that is not read and a list that is empty look the same as numbers.
    NotRead,
    /// The same, and the card says why (`Customize::unread`), in words that fit after the agent's name.
    NotReadBecause(&'static str),
}

/// One kind of what an agent has, and how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Has {
    pub kind: Kind,
    pub hold: Hold,
}

/// An agent's earlier sessions in the project, from the files that its kind keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Earlier {
    /// How many there are, up to `MOST_SESSIONS`.
    pub count: usize,
    /// How long ago the newest was written to, in seconds.
    pub newest: Option<u64>,
    /// The folder where the agent keeps its sessions, as a person writes it (`~/.claude/projects`). None for an agent whose sessions Cursio can only ask it for,
    /// which keeps none in files to read.
    pub lives_in: Option<String>,
}

/// Everything the page of one agent says.
#[derive(Clone, Debug)]
pub struct Data {
    pub vendor: VendorId,
    /// How it stands: the word of its head, and the dot of its mark.
    pub stand: Stand,
    /// Its program, where it is here.
    pub program: Option<Program>,
    /// Its own settings file, as a person writes its place and as it stands on disk; none for an agent that has no such file.
    pub file: Option<FileFact>,
    /// What that file holds at the keys of the agent's card, as the settings sheet of a Thread reads them: what the rows of how it starts are made of. None for an agent that has no such file.
    pub facts: Option<Facts>,
    /// The rules of the permissions lists of the agent's own file, one row each, for the agent whose rules the page takes out by a press (`agent_sheet::rules`); nothing for the others.
    pub rules: agent_sheet::rules::Listed,
    /// The models that the agent listed the last time a Thread of it said them (the value and the name, in its order); none where none did.
    pub models: Vec<(String, String)>,
    /// How Cursio's status stands in it.
    pub status: Status,
    /// Through which file its hooks reach Cursio: the one fact that the head and the line of hooks both say (`hearing`).
    pub hearing: Hearing,
    /// What it has of each of the seven kinds, in the order of Customize.
    pub has: Vec<Has>,
    pub earlier: Earlier,
}

impl Data {
    /// The page of `vendor`, from `found` (what the look at the computer found, with what the window knows laid over it) and the files of `source`.
    pub fn read(vendor: VendorId, known: &Known, found: &Found, source: &Source) -> Data {
        let card = vendor.spec();
        let places = source.places(vendor);
        let program = found.here.then(|| Program {
            version: found.version.clone(),
            place: found.place.as_ref().map(|place| agent_sheet::tilde_in(&places.home, &place.folder)),
        });
        let facts = agent_sheet::Facts::read_in(vendor, &places, &source.project);
        let file = facts.as_ref().and_then(|facts| facts.file.clone());
        let rules = agent_sheet::rules::read(vendor, file.as_ref());
        // How the hooks stand is said once (`hearing`): where the person's own settings have none and the project's files do, they are in place for every line below, as they are for the list.
        let hearing = found.hooks.as_ref().map_or(Hearing::Not, |user| hearing::through(card, user, Some(source.project.as_path())));
        let found = &Found { hooks: found.hooks.clone().map(|user| hearing::standing(user, hearing)), ..found.clone() };
        let health = agents_health::judge(card, found, crate::os_words::windows_words());
        let hooks = health.fact(Of::Hooks);
        let hears = match &found.hooks {
            Some(crate::welcome::Standing::Open | crate::welcome::Standing::Untrusted) => Hears::Not,
            Some(crate::welcome::Standing::Some(..)) => Hears::Part,
            _ => Hears::Other,
        };
        let status = Status { words: agents_health::window_words(&hooks.details()), fault: hooks.grade.why().is_some(), hears };
        let list = customize::read(&source.world());
        let has = Kind::ALL
            .into_iter()
            .map(|kind| {
                let hold = match card.customize.cell(kind) {
                    Cell::Has(_) => {
                        // What the agent reads, as the pill of this kind in Customize lists it narrowed to this agent with its first ticks: so that the names and the count here are
                        // the rows that a press on the line opens. What Cursio put in is something the agent has too; what an installer put in (`Scope::BuiltIn`) is shown by Customize
                        // only when asked for.
                        let theirs = |entry: &customize::Entry| entry.readers.contains(&vendor) && entry.scope != Scope::BuiltIn;
                        let names: Vec<String> = list.rows_where(kind, theirs).into_iter().map(|row| row.name).collect();
                        let count = names.len();
                        Hold::Reads { count, add_in: if count == 0 { add_in(vendor, kind, &places) } else { None }, names }
                    }
                    Cell::Not(why) => Hold::HasNone(why),
                    Cell::Unknown => card.customize.unread_reason(kind).map_or(Hold::NotRead, Hold::NotReadBecause),
                };
                Has { kind, hold }
            })
            .collect();
        Data { vendor, stand: known.stand(), program, file, facts, rules, models: models_listed(card.key), status, hearing, has, earlier: earlier(vendor, source) }
    }

    /// Reads the agent's own settings file again, after a press wrote a key of it: the rows say what the file holds now and never what was asked for. Only the file and what is made of it
    /// are read; the rest of the page stays as it was read.
    pub fn read_file_again(&mut self, source: &Source) {
        let places = source.places(self.vendor);
        self.facts = agent_sheet::Facts::read_in(self.vendor, &places, &source.project);
        self.file = self.facts.as_ref().and_then(|facts| facts.file.clone());
        self.rules = agent_sheet::rules::read(self.vendor, self.file.as_ref());
    }
}

/// Where a person puts a thing of this kind for this agent, as they write it (`~/.codex/skills`): the first place of the card that is in the agent's folder or
/// in the home, a file where the kind is one file. None where the card names only places in a project, where what is there is made by the agent's own installer
/// (a list of plugins is not written by hand), and where Cursio reads it from the card's other facts and there is no file of the person's to name.
fn add_in(vendor: VendorId, kind: Kind, places: &Places) -> Option<String> {
    let place = vendor.spec().customize.cell(kind).place()?;
    place.spots.iter().find_map(|spot| {
        let path = match (spot.shape, spot.base) {
            (Shape::PluginList | Shape::PluginCache, _) => None,
            (Shape::FromCard, _) => match kind {
                Kind::Servers => places.user_servers.clone(),
                _ => None,
            },
            (_, Base::Agent) => Some(crate::os_paths::below(&places.folder, spot.path)),
            (_, Base::Home) => Some(crate::os_paths::below(&places.home, spot.path)),
            (_, Base::Project | Base::BuiltIn) => None,
        }?;
        Some(agent_sheet::tilde_in(&places.home, &path))
    })
}

/// The words of a line of status where they follow a colon: the first letter lower where the first word is a plain one (`Hooks are not installed` after `Needs setup:`), and as they stand where it is a name.
pub fn after_a_colon(words: &str) -> String {
    let first = words.split(' ').next().unwrap_or_default();
    let mut letters = words.chars();
    match letters.next() {
        Some(letter) if first.chars().skip(1).all(|rest| !rest.is_uppercase()) => letter.to_lowercase().chain(letters).collect(),
        _ => words.to_string(),
    }
}

/// The models that the agent with this key listed the last time a Thread of it said them (the value and the name, in its order). Only a window keeps them (`small_jobs`), so a build
/// with no window has none.
#[cfg(feature = "gui")]
fn models_listed(key: &str) -> Vec<(String, String)> {
    crate::small_jobs::listed(key)
}

/// A build with no window has no Thread that listed models.
#[cfg(not(feature = "gui"))]
fn models_listed(_key: &str) -> Vec<(String, String)> {
    Vec::new()
}

/// The sessions of the project that this agent keeps in files, as the list of the project reads them: none for an agent whose sessions Cursio can only ask it for.
fn earlier(vendor: VendorId, source: &Source) -> Earlier {
    let none = Earlier { count: 0, newest: None, lives_in: None };
    let (Ok(product), Some(homes)) = (Product::try_from(vendor), source.homes()) else { return none };
    let now: SystemTime = sessions::wall_now();
    // Every session of the project is asked for, and this agent's own are taken from them: the list of the whole project, cut to its newest `MOST_SESSIONS` with a share for each agent
    // (`sessions::fair_cut`), leaves of this agent what its share and the room gave it, which is not how many it has.
    let told: Vec<_> = sessions::earlier_listed(&source.project, &homes, usize::MAX, now)
        .into_iter()
        .filter(|past| past.product == product)
        .take(MOST_SESSIONS)
        .map(|past| past.told(now))
        .collect();
    // The folder that the card says its files are kept in, below the folder it is read from, as a person writes it.
    let home = source.places(vendor).home;
    let lives_in = vendor.spec().sessions.map(|store| agent_sheet::tilde_in(&home, &store.profile_sessions_dir(store.home_in(&homes))));
    Earlier { count: told.len(), newest: told.iter().map(|session| session.secs_ago).min(), lives_in }
}

pub mod cursio;
#[cfg(test)]
mod cursio_tests;
#[cfg(test)]
mod restart_tests;
pub mod hearing;
#[cfg(test)]
mod hearing_tests;
#[cfg(test)]
mod earlier_tests;
pub mod examples;
#[cfg(test)]
mod examples_tests;
pub mod file_keys;
#[cfg(test)]
mod file_keys_tests;
pub mod starts;
#[cfg(test)]
mod starts_tests;
#[cfg(test)]
mod starts_file_guard_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod profile_menus_tests;
