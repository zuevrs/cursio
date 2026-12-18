//! What the one list of the Agents page knows of an agent beyond the catalogue: whether Cursio can set it up, how far that has gone, and
//! what the row's controls do. A row has one step, Set up, that puts in place together the two things Cursio can give an agent: its
//! hooks (they tell Cursio when the agent works, waits or asks) and the `cursio` skill (it tells the agent how to start and ask other
//! agents with Cursio). In the row's panel, Take Cursio out of it takes both out again, and only what is Cursio's. A row also has a choice
//! of how the agent opens, a Thread or the Terminal, for an agent that has both.
//!
//! Four places of the page used to speak of agents, each in its own words: the row that opened the welcome, the card that taught the
//! agents about Cursio, the switches of how a thread opens and the list of thread agents. What each did, the row does: `welcome::set_up`
//! and `take_out` and `teach_page::teach_apply` are what Set up and Take out call, and `Pick::AcpAgent` is what the choice writes.
//!
//! The decisions are plain functions of facts (`can_of`, `setup_of`, `setup_words`, `line_of`) so that a table can test them; the files
//! are read and written through `Places`, which a test points at a folder of its own so that nothing of a real agent is touched.

use super::teach_page::{SKILL, teach_apply};
use super::*;
use crate::catalogue::{Entry, State};
use crate::library::{Agent as Who, Folders, Library, State as Has};
use crate::agent_page::Hears;
use crate::agent_page::hearing::{self, Hearing};
use crate::vendors::VendorId;
use crate::welcome::Standing as Hooks;
use crate::welcome::stand::Stand;
use crate::wire::PaneInfo;
use crate::{library_skills, plugins};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(in crate::settings_ui) mod bring_in;
#[cfg(test)]
mod bring_in_tests;
pub(in crate::settings_ui) mod context;
#[cfg(test)]
mod context_tests;
pub(in crate::settings_ui) mod press;
pub(in crate::settings_ui) mod switch_on;
#[cfg(test)]
mod switch_on_tests;
use press::{Begin, Course, Press, Presses};

/// What Cursio can put into an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Can {
    /// Hooks, or for pi and OpenCode an extension, that tell Cursio how the agent is.
    pub hooks: bool,
    /// The `cursio` skill, in the agent's own folder of skills.
    pub skill: bool,
}

/// The agent of the first run that a row is, by the name it goes by: the rule that the catalogue uses for what it knows of those.
pub(super) fn follows(entry: &Entry) -> Option<welcome::Agent> {
    welcome::Agent::all().iter().copied().find(|agent| agent.title() == entry.name)
}

/// The agent of the library that reads skills and is this one, if there is one.
fn skill_agent(agent: welcome::Agent) -> Option<Who> {
    Who::try_from(crate::vendors::VendorId::from(agent)).ok().filter(|who| who.has_skills())
}

/// What can be put into this agent: hooks where its card has them (omp tells Cursio how it is by itself, so it has no hooks),
/// and a skill where it reads a folder of them; Gemini and Grok have hooks and no folder of skills (dsh has one, `~/.dsh/skills`, since `p3_11_dsh_skills`). Whether an agent can have hooks is what its card says, so
/// an agent whose card has none yet (Droid: its pages name no file for them) is offered nothing, not a switch that cannot be turned. Whether an agent has hooks is its card's to say (`hooks`: none for omp,
/// and for Hermes Agent, which has neither hooks nor a folder of skills), so a card that says none has nothing here and its row says nothing of being set up. Hooks are read from the card: an agent whose card has none, or that tells
/// Cursio how it is by itself (omp, Antigravity), has nothing to install and no button for it.
pub(super) fn can_of(agent: welcome::Agent) -> Can {
    let card = agent.spec();
    Can { hooks: card.hooks.is_some() && !crate::agents_health::tells_itself(card), skill: skill_agent(agent).is_some() }
}

/// How an agent stands with each of the two, as its files say it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    /// None where the agent can have no hooks.
    pub hooks: Option<Hooks>,
    /// None where the agent has no skills folder.
    pub skill: Option<Has>,
    /// Where the person's own settings have no hook of Cursio's and a file of the project has, through which file Cursio hears the agent (`agent_page::hearing`): the hooks are in place for
    /// every line that says how the agent stands, though `hooks` (what `Set up` writes and `Take out` takes back) says none. None where the person's own settings are the ones that say it.
    pub beside: Option<Hearing>,
}

/// How far an agent is set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Setup {
    /// There is nothing of Cursio's that could be put into this agent.
    Nothing,
    /// All that it can have is in place.
    On,
    /// None of it is.
    Off,
    /// Some of it is: what is missing, a few words each.
    Part(Vec<&'static str>),
    /// What is there cannot be touched, and Set up leaves it alone: why.
    Left(String),
}

/// How far an agent is set up, from how its hooks and its skill stand.
pub(super) fn setup_of(look: &Look) -> Setup {
    if look.hooks.is_none() && look.skill.is_none() {
        return Setup::Nothing;
    }
    let mut missing: Vec<&'static str> = Vec::new();
    let mut present = false;
    let mut left: Option<String> = None;
    match &look.hooks {
        None => {}
        Some(Hooks::Done | Hooks::Itself) => present = true,
        // The project's own file has the hooks, and the agent runs them: Cursio hears it, and there is no step left for the person's own settings.
        Some(Hooks::Open) if look.beside.is_some_and(Hearing::is_beside) => present = true,
        Some(Hooks::Absent | Hooks::Open) => missing.push(tr!("status")),
        Some(Hooks::Some(..)) => {
            present = true;
            missing.push(tr!("part of the status"));
        }
        Some(Hooks::Untrusted) => {
            present = true;
            missing.push(tr!("trust for the status"));
        }
        Some(Hooks::Old) => {
            present = true;
            missing.push(tr!("the newer extension"));
        }
        Some(Hooks::Trouble(why)) => left = Some(why.clone()),
    }
    match &look.skill {
        None => {}
        Some(Has::Installed) => present = true,
        Some(Has::Not) => missing.push(tr!("skill")),
        Some(Has::Different(why)) => left = left.or_else(|| Some(why.clone())),
    }
    if let Some(why) = left {
        Setup::Left(why)
    } else if missing.is_empty() {
        Setup::On
    } else if present {
        Setup::Part(missing)
    } else {
        Setup::Off
    }
}

/// What a row says of how far the agent is set up, and whether that is something to look at. Nothing where there is nothing to set up.
/// A row says only how the agent stands: what Set up does is said in its tooltip, once (P3-6 of the third audit).
pub(super) fn setup_words(can: Can, setup: &Setup) -> Option<(String, bool)> {
    let both = (can.hooks, can.skill);
    if both == (false, false) {
        return None;
    }
    // What it lacks, so that a person is told why there is one of the two only: each sentence is told whole, for a language to word as it likes.
    let (set_up, not_set_up) = match both {
        (true, false) => (tr!("Set up. No skill to teach."), tr!("Not set up. No skill to teach.")),
        (false, true) => (tr!("Set up. It tells Cursio its status by itself."), tr!("Not set up. It tells Cursio its status by itself.")),
        _ => (tr!("Set up."), tr!("Not set up.")),
    };
    match setup {
        Setup::Nothing => None,
        Setup::On => Some((set_up.to_string(), false)),
        Setup::Off => Some((not_set_up.to_string(), false)),
        Setup::Part(missing) => Some((tr_f!("Partly set up. Missing: {}.", missing.join(", ")), true)),
        Setup::Left(why) => Some((tr_f!("Left alone: {why}", why = why), true)),
    }
}

/// What a row is, as far as the person is told: decided here from facts, and drawn by `catalogue_page::rows`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    /// The word of the chip: what the agent's state is called.
    pub status: &'static str,
    /// The agent of the first run that the row can set up: none for one that is not here, or that the first run does not know.
    pub follows: Option<welcome::Agent>,
    /// How far it is set up.
    pub setup: Setup,
    /// How it opens, where it can open both ways: `Some(true)` is a Thread.
    pub opens: Option<bool>,
    /// How much of what tells Cursio the state of the agent in a Terminal tab is still to be put in (`hears_of`).
    pub hears: Hears,
}

/// How much of the agent's hooks is still to be put in, from how its files stand: none of it (`Not`), some of it (`Part`), or nothing that a person could put in (`Other`, also for an
/// agent that has no hooks). It reads the files as `setup_of` does, and says what the page of the agent says of it (`agent_page::Data`).
pub(super) fn hears_of(look: &Look) -> Hears {
    match &look.hooks {
        Some(Hooks::Open) if look.beside.is_some_and(Hearing::is_beside) => Hears::Other,
        Some(Hooks::Open | Hooks::Untrusted) => Hears::Not,
        Some(Hooks::Some(..)) => Hears::Part,
        _ => Hears::Other,
    }
}

/// Whether the person uses this agent in a Terminal tab, which is the one place where its hooks show: they tell Cursio when the agent works, waits or asks, and a Thread has that from the
/// agent's own protocol. An agent that can open both ways is in a Terminal where the choice says so; one that opens one way only is where its card puts it.
fn used_in_terminal(entry: &Entry, line: &Line) -> bool {
    in_terminal(entry, line.opens)
}

/// `used_in_terminal` from the choice of how the agent opens (`Line::opens`: none for an agent that opens one way only).
fn in_terminal(entry: &Entry, opens: Option<bool>) -> bool {
    opens.map_or(entry.kind == crate::catalogue::Kind::TerminalOnly, |thread| !thread)
}

/// How far the agent is set up as the LIST of agents tells it. The list says a step is left only where the agent is used in a Terminal tab and the hooks that show its state there are
/// not all in place: an agent that works in a Thread, or whose hooks are in place and only its skill is not, works fully as it is, and its row says how it stands (the page of the agent
/// has the step). What is left alone (`Left`) is not a step and is kept.
pub(super) fn listed_setup(entry: &Entry, line: &Line) -> Setup {
    let hooks_wanted = matches!(line.hears, Hears::Not | Hears::Part) && used_in_terminal(entry, line);
    if matches!(line.setup, Setup::Off | Setup::Part(_)) && !hooks_wanted { Setup::On } else { line.setup.clone() }
}

/// The row of an agent as the list of agents tells it: its line with the step that the list asks (`listed_setup`).
pub(super) fn listed_line(entry: &Entry, line: &Line) -> Line {
    Line { setup: listed_setup(entry, line), ..line.clone() }
}

/// The word that tells how an agent stands: what Check learned, or that it is being asked now.
pub(super) fn status_of(state: &State, busy: bool) -> &'static str {
    if busy { tr!("checking\u{2026}") } else { state.word() }
}

/// How the list of agents tells where an agent opens (`Line::opens`): `Some(true)` for a Thread and `Some(false)` for the Terminal where the agent can open both ways, and none where it opens one
/// way only (there is no choice to ask). The row (`line_for`) and the line of what was heard of the agent (`agent_heard`) both ask it here, so that the two never say another way.
pub(super) fn opens_as(config: &Config, entry: &Entry) -> Option<bool> {
    let thread = agents::opens_in(config, &entry.name) == agents::Form::Chat;
    agents::both_ways().contains(&entry.name.as_str()).then_some(thread)
}

/// What a row is. `opens` is how the row tells where the agent opens (`opens_as`), and `look` how an agent of the first run stands, which is asked only for an agent that is here and can be set up.
pub(super) fn line_of(entry: &Entry, state: &State, busy: bool, opens: Option<bool>, look: &dyn Fn(welcome::Agent) -> Look) -> Line {
    let follows = follows(entry).filter(|_| *state != State::NotFound);
    let looked = follows.map(look);
    Line {
        status: status_of(state, busy),
        follows,
        setup: looked.as_ref().map_or(Setup::Nothing, setup_of),
        opens,
        hears: looked.as_ref().map_or(Hears::Other, hears_of),
    }
}

/// Whether this window keeps its data in a folder that is not the person's own: the data folder of the window (`config::data_dir`, which `CURSIO_HOME` moves: a trial window, a scripted run) is not
/// the one that a Cursio of theirs has (`os_paths::data_dir`). The folders of the agents are the person's whichever it is, and a window of such a world only looks at how an agent stands
/// there (b2362).
#[cfg(not(test))]
fn keeps_data_apart() -> bool {
    !same_folder(&crate::config::data_dir(), &crate::os_paths::data_dir())
}

/// A test never asks the environment (the data folder of a test process is always a folder of its own, and `os_paths::data_dir` is not there to compare it with): a test says whether a window
/// keeps its data apart by the `Places` it gives (`Places::trial_under`).
#[cfg(test)]
fn keeps_data_apart() -> bool {
    false
}

/// Whether two paths are one folder: as they are written (the usual case, which asks the disk nothing: the rows of Settings, Agents ask it every time they are drawn), else as the system says it
/// where both are there (a link; Windows, which spells `C:\Users\Me` and `c:/users/me` as one), else, on Windows, with no difference of case or of kind of slash.
pub(super) fn same_folder(one: &std::path::Path, other: &std::path::Path) -> bool {
    if one == other {
        return true;
    }
    if let (Ok(one), Ok(other)) = (std::fs::canonicalize(one), std::fs::canonicalize(other)) {
        return one == other;
    }
    // Where one of them is not there to be made canonical, the words of the two are held up as every other list of folders holds them
    // (`os_fs::same_place`: on Windows the slash, the `\\?\` and the capitals of any alphabet are no difference; on a Mac the two are equal or are not).
    crate::os_fs::same_place(one, other)
}

/// What a window that keeps its data apart says when it is asked to write in the folders of an agent: that it does not.
const TRIAL_WORDS: &str = tr_const!("this window keeps its data in a folder of its own, so it leaves the folders of the agents as they are");

/// The one line that `change` and `change_hooks_only` give back for an agent in a window that keeps its data apart.
fn left_alone(agent: welcome::Agent) -> Vec<String> {
    vec![format!("{}: {}", agent.title(), tr!(TRIAL_WORDS))]
}

/// Where the files of the agents are read and written. A test gives it a folder of its own: every card that has hooks and no place in `Folders` keeps its folder
/// where its card says (`others`, made from the registry: Grok, dsh, Droid, Devin and Antigravity, and a card that is added), and every other agent's files, the
/// extension of pi and OpenCode too, are in the folder that `Folders` gives it.
#[derive(Clone)]
pub(crate) struct Places {
    pub library: Library,
    pub folders: Folders,
    /// A throwaway home, a test's own, and not this person's computer.
    throwaway: bool,
    /// Whether the data folder of this window is not the person's own (a trial: `CURSIO_HOME` is a folder of its own) while the folders of the agents are still the person's. Such a window
    /// shows how an agent stands there and never writes in its folders (b2362).
    trial: bool,
    /// In a throwaway home, the folders of the cards that have hooks and no place in `Folders`, by card. Empty on this person's computer.
    others: Vec<(crate::vendors::VendorId, PathBuf)>,
    /// The project of the tab in front, whose settings files an agent reads beside the person's own: where Cursio's hooks stand in one of them it hears the agent (`agent_page::hearing`). It is only read.
    project: Option<PathBuf>,
}

impl Places {
    /// This person's computer: where each agent keeps its things, as the environment says.
    pub(crate) fn current() -> Places {
        Places { library: Library::current(), folders: Folders::current(), throwaway: false, trial: keeps_data_apart(), others: Vec::new(), project: None }
    }

    /// The same, for the project of the tab in front: the files of that project are asked too for how an agent is heard.
    pub(crate) fn beside(self, project: Option<PathBuf>) -> Places {
        Places { project, ..self }
    }

    /// A home of a test's own, with a library of its own in it.
    #[cfg(any(test, feature = "offscreen"))]
    pub(crate) fn under(home: &std::path::Path) -> Places {
        Places {
            library: Library::at(home.join("library")),
            folders: Folders::under(home),
            throwaway: true,
            trial: false,
            others: welcome::Agent::all()
                .iter()
                .copied()
                .filter(|agent| agent.spec().hooks.is_some() && Who::try_from(crate::vendors::VendorId::from(*agent)).is_err())
                .map(|agent| (agent.id(), agent.spec().default_home_in(home)))
                .collect(),
            project: None,
        }
    }

    /// The same home, seen by a window whose data folder is `data` and not the person's own: its library is in that folder, and it writes nothing in the folders of the agents.
    #[cfg(test)]
    pub(crate) fn trial_under(data: &std::path::Path, home: &std::path::Path) -> Places {
        Places { library: Library::at(data.join("library")), trial: true, ..Places::under(home) }
    }

    /// Whether this window keeps its data in a folder of its own (a trial window): it shows how an agent stands and never writes in the folders of an agent, nor takes anything out of
    /// them. The two sheets that take Cursio out (`leave.rs`) are refused there for the same reason.
    pub(super) fn keeps_apart(&self) -> bool {
        self.trial
    }

    /// Whether this is a home that a test made (`Places::under`), and not this computer's own: a test that opens a sheet which takes things out checks it first, so that none can
    /// ever take anything out of a real agent's folder by a page that was never told where the files are.
    #[cfg(test)]
    pub(super) fn is_throwaway(&self) -> bool {
        self.throwaway
    }

    /// The folder of a card that has hooks and no place in `Folders` (Grok's, dsh's, Droid's, Devin's and Antigravity's, and a card that is added), in a throwaway home: where its hooks are put and read.
    fn kept_other(&self, agent: welcome::Agent) -> Option<&std::path::Path> {
        self.others.iter().find(|(id, _)| *id == agent.id()).map(|(_, folder)| folder.as_path())
    }

    /// The folder where omp reads its extensions from, which is where its optional context extension goes (`context`): omp's own on this person's computer, as `cursio hooks install omp --context`
    /// takes it (`vendors::omp::omp_folder`: the account in use, and what the environment says), and the card's folder in a throwaway home.
    fn omp_folder(&self) -> PathBuf {
        if self.throwaway { self.folders.omp.clone() } else { crate::vendors::omp::omp_folder() }
    }

    /// The named profile of omp that the environment selects, on this person's computer: a profile reads its own folder of extensions, so Cursio puts nothing in the default one then. A throwaway home
    /// has none, so that what a test or a picture shows never depends on the shell that it was started from.
    fn omp_profile(&self) -> Option<String> {
        if self.throwaway { None } else { crate::plugins::omp_context::Around::here(false).profile }
    }

    /// How an agent's hooks stand. This person's computer is read as the first run reads it.
    fn hooks(&self, agent: welcome::Agent) -> Hooks {
        if !self.throwaway {
            return welcome::standing_running(agent);
        }
        let folder = match self.kept_other(agent) {
            Some(folder) => folder.to_path_buf(),
            None => match Who::try_from(crate::vendors::VendorId::from(agent)) {
                Ok(who) => self.folders.folder(who).to_path_buf(),
                Err(()) => return Hooks::Absent,
            },
        };
        let hooked = match plugins::Which::from_word(agent.spec().key) {
            Some(which) => plugins::hooked_in(which, &folder).0,
            None => crate::install::hooked_in_folder(agent.spec().key, &folder).0,
        };
        welcome::standing_of(&hooked, true)
    }

    /// The file that holds an agent's hooks, in the folder where Set up writes it, as the agent's card names it (the last part of the place
    /// that it gives). None where the hooks are not a file of that folder: the extension of pi and OpenCode has a place of its own.
    pub(super) fn hooks_file(&self, agent: welcome::Agent) -> Option<PathBuf> {
        if plugins::Which::from_word(agent.spec().key).is_some() {
            return None;
        }
        // Not the folder of a card that keeps its things in a root beside it (`own_places`: Antigravity's): the hooks file of that card is not "a file of that folder".
        let folder = match self.kept_other(agent).filter(|_| agent.spec().own_places.is_empty()) {
            Some(folder) => folder.to_path_buf(),
            None => self.folders.folder(Who::try_from(crate::vendors::VendorId::from(agent)).ok()?).to_path_buf(),
        };
        let (_, place) = crate::install::hooked_in_folder(agent.spec().key, &folder);
        let name = crate::os_paths::last_part(&place);
        (!name.is_empty()).then(|| folder.join(name))
    }

    /// How an agent stands with the hooks and the skill.
    pub(super) fn look(&self, agent: welcome::Agent) -> Look {
        let can = can_of(agent);
        let skill = skill_agent(agent)
            .filter(|who| self.folders.skills_dir(*who).is_some())
            .map(|who| library_skills::state_for(&self.library, &self.folders, who, SKILL));
        let hooks = can.hooks.then(|| self.hooks(agent));
        // How Cursio hears the agent is said once, where the person's own settings leave it open (`agent_page::hearing`): the project's files are asked then, and for no other agent.
        let beside = hooks.as_ref().map(|user| hearing::through(agent.spec(), user, self.project.as_deref())).filter(|hearing| hearing.is_beside());
        Look { hooks, skill, beside }
    }

    /// Puts the hooks in, or takes them out: what was said, and what went wrong. A throwaway home gets the extension of pi and OpenCode written
    /// in its own folder, as `cursio hooks install` writes it in the real one (`plugins::command_in`): a test that presses `Install extension` must
    /// see a file change, or it proves nothing of the button.
    fn change_hooks(&self, agent: welcome::Agent, remove: bool) -> (Vec<String>, Option<String>) {
        if !self.throwaway {
            return if remove { welcome::take_out(agent) } else { welcome::set_up(agent) };
        }
        let verb = if remove { "uninstall" } else { "install" };
        match (self.kept_other(agent), Who::try_from(crate::vendors::VendorId::from(agent))) {
            (Some(folder), _) => crate::install::change_in_folder(verb, agent.spec().key, folder),
            (None, Ok(who)) => match plugins::Which::from_word(agent.spec().key) {
                Some(which) => plugins::command_in(verb, which, self.folders.folder(who), false),
                None => crate::install::change_in_folder(verb, agent.spec().key, self.folders.folder(who)),
            },
            _ => (Vec::new(), None),
        }
    }
}

impl Places {
    /// What `change_hooks(agent, remove)` would do, said and not done: the same file in the same place, and nothing written.
    fn would_change_hooks(&self, agent: welcome::Agent, remove: bool) -> (Vec<String>, Option<String>) {
        if !self.throwaway {
            return if remove { welcome::would_take_out(agent) } else { welcome::would_set_up(agent) };
        }
        let verb = if remove { "uninstall" } else { "install" };
        match (self.kept_other(agent), Who::try_from(crate::vendors::VendorId::from(agent))) {
            (Some(folder), _) => crate::install::would_change_in_folder(verb, agent.spec().key, folder),
            (None, Ok(who)) => match plugins::Which::from_word(agent.spec().key) {
                Some(which) => plugins::command_in(verb, which, self.folders.folder(who), true),
                None => crate::install::would_change_in_folder(verb, agent.spec().key, self.folders.folder(who)),
            },
            _ => (Vec::new(), None),
        }
    }
}

/// Whether `text`, the file of an agent's hooks after the edit that takes Cursio's hooks out of it, holds nothing but what that edit leaves of a file that was all Cursio's: no text at all,
/// or an object of JSON whose every value is empty, and the `version` that Cursor's file carries (`{}` is what Claude Code, Codex, Gemini and Droid are left with, and
/// `{"version": 1}` Cursor). Anything else is somebody's, and so is a text that is no JSON.
pub(super) fn left_by_the_edit(text: &str) -> bool {
    fn empty(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Null => true,
            serde_json::Value::String(text) => text.is_empty(),
            serde_json::Value::Array(items) => items.iter().all(empty),
            serde_json::Value::Object(members) => members.values().all(empty),
            serde_json::Value::Bool(_) | serde_json::Value::Number(_) => false,
        }
    }
    if text.trim().is_empty() {
        return true;
    }
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Object(members)) => members.iter().all(|(key, value)| key == "version" || empty(value)),
        _ => false,
    }
}

/// What stood in an agent's folders before a Set up, so that a Set up that fails half-way takes back what it wrote and nothing that was
/// there: the person's own files are never among what is taken back, only what this run made.
pub(super) struct Before {
    agent: welcome::Agent,
    who: Option<Who>,
    /// The folder of the agent, and the folder of its skills: whether each was there.
    folder: Option<(PathBuf, bool)>,
    skills: Option<(PathBuf, bool)>,
    /// Whether the skill stood in the folder of skills (linked, copied, or something else of that name).
    skill_was: bool,
    /// Whether none of Cursio's hooks were in the agent's settings, and the file that holds them with whether it was there, and whether the
    /// copy that an edit of it keeps (`install::backup_path`) was.
    hooks_none: bool,
    hooks_file: Option<(PathBuf, bool)>,
    backup_was: bool,
}

impl Before {
    pub(super) fn of(places: &Places, agent: welcome::Agent) -> Before {
        let who = skill_agent(agent);
        let was = |place: PathBuf| {
            let there = place.exists();
            (place, there)
        };
        let skills = who.and_then(|who| places.folders.skills_dir(who));
        let hooks_file = places.hooks_file(agent);
        Before {
            agent,
            who,
            folder: who.map(|who| was(places.folders.folder(who).to_path_buf())),
            skill_was: who.filter(|_| skills.is_some()).is_some_and(|who| library_skills::state_for(&places.library, &places.folders, who, SKILL) != Has::Not),
            skills: skills.map(was),
            hooks_none: matches!(places.hooks(agent), Hooks::Open | Hooks::Absent),
            backup_was: hooks_file.as_deref().is_some_and(|file| crate::install::backup_path(file).exists()),
            hooks_file: hooks_file.map(was),
        }
    }

    /// Puts back what a Set up that failed had written: the skill if it put it there, Cursio's hooks if none were there, the file of the hooks
    /// if it made the file, and the folders that it made when nothing is in them. One plain line that says so, or what could not be put back.
    pub(super) fn take_back(&self, places: &Places) -> String {
        let title = self.agent.title();
        let mut left: Vec<String> = Vec::new();
        if let Some(who) = self.who.filter(|_| !self.skill_was)
            && places.look(self.agent).skill == Some(Has::Installed)
        {
            let plan = library_skills::skills_plan(&places.library, who, &places.folders, &[SKILL.to_string()], true);
            left.extend(library_skills::apply(&plan).into_iter().filter(|line| line.bad).map(|line| line.text));
        }
        // Whether the run put its hooks in: none stood before it, and some stand now. Asked once, before they are taken out, for the file below.
        let ours_in_it = self.hooks_none && !matches!(places.hooks(self.agent), Hooks::Open | Hooks::Absent);
        if ours_in_it {
            let (_, problem) = places.change_hooks(self.agent, true);
            left.extend(problem.map(|problem| format!("{title}: {problem}")));
        }
        // A file of the hooks that this run made is the run's own, and so is the copy that the edit which took the hooks out kept of it, while it holds what the run put there and
        // nothing else (b4624). What is there NOW decides it, not what was there before the run: the agent or the person may have written in it since, or made it themselves while
        // the run went, and a file that somebody wrote is theirs. Cursio's hooks are out of it by now, so what is left in a file that was all the run's is the empty shell that the
        // edit leaves (`left_by_the_edit`); more than that, or a file that none of the run's hooks were in, stays as it is, with its copy.
        if let Some((file, _)) = self.hooks_file.as_ref().filter(|(_, was)| !was) {
            let backup = crate::install::backup_path(file);
            // Whether the file stays, with its copy: it is not the run's own, or it holds more than the run put there.
            let keep = file.is_file()
                && match (self.hooks_none, ours_in_it) {
                    // The run put none of its hooks there: a file that stands there now is somebody's, and nothing is said of it.
                    (true, false) => true,
                    // Its hooks are out of it above: what is left decides.
                    (true, true) => match std::fs::read_to_string(file) {
                        Ok(text) if left_by_the_edit(&text) => false,
                        Ok(_) => {
                            left.push(tr_f!("{file} holds more than this try put in, so it was kept", file = crate::install::shown(file)));
                            true
                        }
                        Err(error) => {
                            left.push(format!("{title}: {}", crate::io_words::cannot("read", crate::install::shown(file), &error)));
                            true
                        }
                    },
                    // Hooks stood somewhere before the run, so none were taken out of this file above: it is judged as it always was.
                    (false, _) => false,
                };
            if !keep {
                for gone in [Some(file), (!self.backup_was).then_some(&backup)].into_iter().flatten() {
                    if gone.is_file()
                        && let Err(error) = std::fs::remove_file(gone)
                    {
                        left.push(format!("{title}: {}", crate::io_words::cannot("take away", crate::install::shown(gone), &error)));
                    }
                }
            }
        }
        // A folder is taken away only while it is empty (`remove_dir`): what a person or the agent put in it since is theirs.
        for (place, was) in [&self.skills, &self.folder].into_iter().flatten() {
            if !was {
                let _ = std::fs::remove_dir(place);
            }
        }
        match left.into_iter().next() {
            None => tr_f!("{title} was left as it was before this try", title = title),
            Some(first) => tr_f!("{title}: what this try put in could not all be taken away again: {first}", title = title, first = first),
        }
    }
}

/// What Set up does for one agent, or what taking Cursio out of it does (`remove`): the skill is linked or unlinked, and the hooks are put
/// in or taken out, each only as far as they are Cursio's. What went wrong, a line each; what went well is read from the files afterwards.
/// A Set up goes skill first and puts the hooks in only when the skill is in, and one that fails takes back what it wrote (`Before`) and
/// says so in a last line, so that it leaves an agent as it found it and not set up by half. What the agent has of its own where the skill would go
/// (a folder, a file or a link to somewhere else) is left as it is and is no failure: the hooks go in all the same, and the row of Settings, Agents says
/// that the skill was left alone (`setup_of`).
pub(crate) fn change(places: &Places, agent: welcome::Agent, remove: bool) -> Vec<String> {
    // A window whose data folder is not the person's own leaves the folders of their agents as they are: it says so, and writes nothing there (nor takes anything out).
    if places.trial {
        return left_alone(agent);
    }
    // Taking out is its two halves one after the other, the skill and then the hooks: the sheet of `Take Cursio out of all my agents` (`leave.rs`) runs the same two as two steps
    // of its own, for every agent at a time, so that it says after each what came of it. There is one way to take either out.
    if remove {
        let mut trouble = take_out_skill(places, agent);
        trouble.extend(take_out_hooks(places, agent));
        return trouble;
    }
    let mut trouble: Vec<String> = Vec::new();
    let before = Before::of(places, agent);
    if let Some(who) = skill_agent(agent) {
        // An agent that is here may not have made its folder yet: the first run makes it too, and the skill is linked into it.
        let _ = std::fs::create_dir_all(places.folders.folder(who));
        // The plan says by its typed cause, and not by the words of its line, that the place is the agent's own: nothing is asked of `teach_apply` then, which would say it as a
        // line that is `bad` for the command line's sake, and which leaves the note at the start of a session out beside a skill that is not Cursio's.
        let own = library_skills::skills_plan(&places.library, who, &places.folders, &[SKILL.to_string()], false).left_alone();
        if !own {
            trouble.extend(teach_apply(&places.library, &places.folders, false, &[who]).into_iter().filter(|(_, bad)| *bad).map(|(line, _)| line));
        }
    }
    if can_of(agent).hooks && trouble.is_empty() {
        let (_, problem) = places.change_hooks(agent, false);
        trouble.extend(problem.map(|problem| format!("{}: {problem}", agent.title())));
    }
    if !trouble.is_empty() {
        trouble.push(before.take_back(places));
    }
    trouble
}

/// The first half of taking Cursio out of an agent: its `cursio` skill link, taken out as far as it is Cursio's (a skill of the person's own with that name is left as it is). What
/// went wrong, a line each; nothing where the agent has no folder of skills.
pub(super) fn take_out_skill(places: &Places, agent: welcome::Agent) -> Vec<String> {
    if places.trial {
        return left_alone(agent);
    }
    match skill_agent(agent) {
        Some(who) => teach_apply(&places.library, &places.folders, true, &[who]).into_iter().filter(|(_, bad)| *bad).map(|(line, _)| line).collect(),
        None => Vec::new(),
    }
}

/// The second half: the hooks of the agent (for pi and OpenCode their extension), taken out as far as they are Cursio's. What went wrong, a line each, with the agent's name first.
pub(super) fn take_out_hooks(places: &Places, agent: welcome::Agent) -> Vec<String> {
    if places.trial {
        return left_alone(agent);
    }
    if !can_of(agent).hooks {
        return Vec::new();
    }
    let (_, problem) = places.change_hooks(agent, true);
    problem.map(|problem| format!("{}: {problem}", agent.title())).into_iter().collect()
}

/// What taking Cursio out of an agent would change, said and not done: the link of its skill and its hooks (for pi and OpenCode their extension), each with its path and only as far as it is
/// Cursio's (what a person made, or changed after Cursio put it there, is not in it). A line each; the one line that says nothing would change where there is nothing.
pub(super) fn take_out_look(places: &Places, agent: welcome::Agent) -> Vec<String> {
    if places.trial {
        return left_alone(agent);
    }
    let mut lines: Vec<String> = Vec::new();
    if let Some(who) = skill_agent(agent) {
        let plan = library_skills::skills_plan(&places.library, who, &places.folders, &[SKILL.to_string()], true);
        if plan.changes() {
            lines.extend(plan.text().into_iter().filter(|line| !line.bad).map(|line| line.text));
        }
    }
    if can_of(agent).hooks {
        let (said, problem) = places.would_change_hooks(agent, true);
        // A dry run ends its line by saying that nothing was done: here that is what the page says in its own words.
        lines.extend(said.into_iter().map(|line| {
            let line = line.strip_suffix(" (nothing was written)").or_else(|| line.strip_suffix(" (nothing was removed)")).unwrap_or(&line).to_string();
            if line.starts_with(agent.title()) { line } else { format!("{}: {line}", agent.title()) }
        }));
        lines.extend(problem.map(|problem| format!("{}: {problem}", agent.title())));
    }
    if lines.is_empty() {
        lines.push(tr!("Nothing would change.").to_string());
    }
    lines
}

/// What kind of thing a `Put` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PutKind {
    /// A folder that is made.
    Folder,
    /// A link of Cursio's skill that is made, or made again where an older link led to a library that is gone.
    Link,
    /// A link of Cursio's skill that is taken away.
    Unlink,
    /// Cursio's hooks go into the agent's settings; for pi and OpenCode their extension.
    Hooks,
}

/// One thing that Set up writes, found without writing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Put {
    /// Whose folder it is in: the agent that is set up, or OpenCode, the one other agent whose folder Set up of an agent writes in (`PutIn`).
    pub agent: welcome::Agent,
    pub kind: PutKind,
    /// The folder, the link or the file. None for hooks that are not one file of the agent's folder (the extension of pi and OpenCode has a place of its own).
    pub place: Option<PathBuf>,
    /// What the writer's own dry run says of it, as it says it: the hooks only, for the folders and the links are the place.
    pub says: Vec<String>,
}

/// What Set up would write for one agent: everything `change(places, agent, false)` does, in the order it does it. Every `Put` is in the agent's own folder but one: where OpenCode has its
/// own link of the skill and Claude Code is set up, that link is taken away (OpenCode reads Claude Code's, `library_skills::Step::GiveWay`), and that `Put` is OpenCode's. A skill of the
/// agent's own where the link would go is left alone and the hooks go in all the same (`left_alone`), and what would fail is in `trouble`, a line each, as `change` would say it. What is
/// kept in Cursio's own library (the note that OpenCode was given the skill by Claude Code's link) is Cursio's and is no `Put`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PutIn {
    pub puts: Vec<Put>,
    pub left_alone: bool,
    pub trouble: Vec<String>,
}

/// The folders of `path` that are not there, the outermost first: the ones that `create_dir_all` would make.
fn missing_dirs(path: &std::path::Path) -> Vec<PathBuf> {
    let mut missing: Vec<PathBuf> = path.ancestors().take_while(|each| !each.as_os_str().is_empty() && !each.exists()).map(PathBuf::from).collect();
    missing.reverse();
    missing
}

/// What `change(places, agent, false)` would do, said and not done: the folder that is made first, the plan of the skill (`library_skills`) and the dry run of the hooks, which are the
/// code that the write runs, so that what is shown before the press and what the press writes cannot differ (`welcome::choice::changes`, which the first run's card says it by).
pub(crate) fn would_put_in(places: &Places, agent: welcome::Agent) -> PutIn {
    use library_skills::Step;
    fn add(put: &mut PutIn, agent: welcome::Agent, kind: PutKind, place: &std::path::Path) {
        put.puts.push(Put { agent, kind, place: Some(place.to_path_buf()), says: Vec::new() });
    }
    let mut put = PutIn::default();
    // A window whose data folder is not the person's own writes nothing in the folders of the agents (`change`).
    if places.trial {
        put.trouble = left_alone(agent);
        return put;
    }
    if let Some(who) = skill_agent(agent) {
        // `change` makes the agent's folder first and plans the skill after, so the plan is asked as of an agent that has made it.
        let folder = places.folders.folder(who);
        for place in missing_dirs(folder) {
            add(&mut put, agent, PutKind::Folder, &place);
        }
        let names = [SKILL.to_string()];
        let plan = if !folder.is_dir() && who.spec().folder_is_its_own(folder) {
            library_skills::skills_plan_made(&places.library, who, &places.folders, &names)
        } else {
            library_skills::skills_plan(&places.library, who, &places.folders, &names, false)
        };
        put.left_alone = plan.left_alone();
        // A skill of the agent's own where the link would go is no fault, and nothing of the plan is done then: only a fault of the plan is trouble.
        if !put.left_alone {
            put.trouble.extend(plan.text().into_iter().filter(|line| line.bad).map(|line| line.text));
            for step in &plan.steps {
                let (whose, kind, link) = match step {
                    Step::Link { link, .. } | Step::Relink { link, .. } => (agent, PutKind::Link, link),
                    Step::Unlink { link, .. } => (agent, PutKind::Unlink, link),
                    Step::GiveWay { link, .. } => (welcome::Agent::OpenCode, PutKind::Unlink, link),
                    Step::PutBack { link, .. } => (welcome::Agent::OpenCode, PutKind::Link, link),
                    Step::Keep { .. } | Step::Refuse { .. } | Step::Cover { .. } | Step::Uncover { .. } => continue,
                };
                // A link is made in a folder that may not be there either: the folders of the link that are not, outermost first, and the ones of an earlier put are not said twice.
                if kind == PutKind::Link {
                    for place in link.parent().map(missing_dirs).unwrap_or_default() {
                        if !put.puts.iter().any(|each| each.place.as_deref() == Some(place.as_path())) {
                            add(&mut put, whose, PutKind::Folder, &place);
                        }
                    }
                }
                add(&mut put, whose, kind, link);
            }
        }
    }
    // The hooks go in after the skill, and only when the skill did not fail (`change`).
    if can_of(agent).hooks && put.trouble.is_empty() {
        let (says, problem) = places.would_change_hooks(agent, false);
        put.puts.push(Put { agent, kind: PutKind::Hooks, place: places.hooks_file(agent), says });
        put.trouble.extend(problem.map(|problem| format!("{}: {problem}", agent.title())));
    }
    put
}

/// What the line under a row asks for when it offers `Install hooks` or `Install extension`: the hooks, or the extension of pi and OpenCode, of this
/// agent and nothing else. Set up is all that Cursio gives an agent, the skill first, and it puts the hooks in only when the skill is in, so that it
/// never leaves an agent half set up (`change`); the button of the line says no more than the hooks, so a skill that is in the way (a folder of the
/// person's own where Cursio's link would go) is none of its business: it is not touched, and the hooks go in all the same. What went wrong, a line
/// each, as `change` says it.
pub(crate) fn change_hooks_only(places: &Places, agent: welcome::Agent) -> Vec<String> {
    if places.trial {
        return left_alone(agent);
    }
    let (_, problem) = places.change_hooks(agent, false);
    problem.map(|problem| format!("{}: {problem}", agent.title())).into_iter().collect()
}

/// How much of a computer's name `setup_failed` shows: the line is one sentence in a column that wraps, and a name is the person's own.
const SETUP_PLACE_MOST: usize = 32;

/// What a failed Set up or Take out says first, over the lines that say why (`build134_rex_small_words`, row 8 of Rex's 40 small things): what could
/// not be done, and for which agent, and on which computer when it is not this one. The lines under it start with the agent's name too
/// (`library_skills`, `install`), so a line that is copied out of the page alone still says whose it is. The sentence has its subject first
/// (`Cursio could not be set up for Codex`): an error that opens with `Could not` fails `words_test` (r182 mended the first wording to this).
pub(super) fn setup_failed(agent: welcome::Agent, remove: bool, on: Option<&str>) -> String {
    let title = agent.title();
    // The computer, when it is not this one, cut to its room.
    let place = on.map(str::trim).filter(|computer| !computer.is_empty()).map(|computer| {
        let shown = crate::graphemes::head(computer, SETUP_PLACE_MOST);
        format!("{}{}", shown.trim_end(), if shown.len() < computer.len() { "\u{2026}" } else { "" })
    });
    match (remove, place) {
        (true, None) => tr_f!("Cursio could not be taken out of {title}", title = title),
        (true, Some(place)) => tr_f!("Cursio could not be taken out of {title} on {place}", title = title, place = place),
        (false, None) => tr_f!("Cursio could not be set up for {title}", title = title),
        (false, Some(place)) => tr_f!("Cursio could not be set up for {title} on {place}", title = title, place = place),
    }
}

/// What a failed change leaves under the row: the title first and then the lines that say why (`change`), and nothing when nothing failed.
pub(super) fn failed_lines(agent: welcome::Agent, remove: bool, trouble: Vec<String>) -> Vec<String> {
    if trouble.is_empty() {
        return trouble;
    }
    let mut said = vec![setup_failed(agent, remove, None)];
    said.extend(trouble);
    said
}

/// What a row says of whether Cursio has heard the agent (`build195` h4): whether a pane of it has told Cursio how it stands, by a hook or by its
/// own report, and how long ago. `Heard just now`, `Heard 2m ago`, `Heard 3h ago`, `Heard yesterday`, or `Not heard yet` where no pane of the
/// agent has: never a claim about the past that no pane stands behind. The time is `elapsed::ago`, the one spelling of a time that the window has
/// (`2m` and `3h`, never `2 min` and never `3 h`: `words_test::spelled_time`).
pub(super) fn heard_word(ago: Option<Duration>) -> String {
    match ago {
        Some(ago) => tr_f!("Heard {}", crate::elapsed::ago(ago.as_secs())),
        None => tr!("Not heard yet").to_string(),
    }
}

/// What the hooks line says of whether the agent was heard: what `heard_word` says of a pane that was, and `Not heard yet` only where the agent is used in a Terminal tab, which is the one place that hooks
/// can be heard from. An agent that works in a Thread tells Cursio how it stands by its own protocol, so for it a word that says nothing was heard says what cannot happen, and nothing is said.
pub(super) fn heard_said(ago: Option<Duration>, in_a_terminal: bool) -> Option<String> {
    (ago.is_some() || in_a_terminal).then(|| heard_word(ago))
}

/// How long ago each agent was last heard, from the panes that the session server lists: a pane counts for the agent that it says it is in its
/// own words (the program in the pane may be only the one that talks to it), or else the agent whose program runs in it, and the newest word of
/// an agent's panes is the one that stands. A pane that has not been heard (`PaneInfo::heard_secs`) and a program that is no agent count for none.
pub(super) fn heard_by_agent(panes: &[PaneInfo]) -> HashMap<VendorId, Duration> {
    let mut heard: HashMap<VendorId, Duration> = HashMap::new();
    for pane in panes {
        let Some(secs) = pane.heard_secs else { continue };
        let named = pane.status.as_ref().and_then(|status| status.agent.as_deref()).and_then(crate::vendors::by_name);
        let Some(agent) = named.or_else(|| crate::vendors::by_binary(&pane.process)) else { continue };
        let ago = Duration::from_secs(secs);
        heard.entry(agent).and_modify(|newest| *newest = (*newest).min(ago)).or_insert(ago);
    }
    heard
}

/// The panes of this computer's session server, as `cursio ps` lists them: none where no server answers, and the rows then say `Not heard yet`,
/// which is all that this window knows.
fn heard_panes() -> Vec<PaneInfo> {
    crate::control::connect_to(None, false).and_then(|mut line| crate::control::panes_of(&mut line)).unwrap_or_default()
}

/// What a press changes in an agent's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    /// Set up: the skill and the hooks, together.
    SetUp,
    /// Take Cursio out of it: both, and only what is Cursio's.
    TakeOut,
    /// The line under a row: the hooks, or the extension, alone.
    HooksOnly,
}

/// What the steps of the list remember between frames.
#[derive(Default)]
pub(super) struct SetUp {
    /// Test override: where the files are, so that a window test never touches this person's home.
    pub(super) places: Option<Places>,
    /// How long ago each agent was last heard when the server was last asked (`heard_ask`), and when it answered: the word on a row grows older
    /// with the page, and only a page that is opened again asks the server again.
    heard: HashMap<VendorId, Duration>,
    heard_at: Option<Instant>,
    _heard: Option<Task<()>>,
    /// What each press of a button of the page is doing and what it came to (the owner's A741): the agent whose files are being changed says so in its row until the
    /// change is over and no other press is heard meanwhile, a line under a row says where its move goes and then its version, what went wrong stands under the row, and
    /// all of it is there after a visit to another page and back, for ten minutes after the press ended (`press.rs`). It is the window's own model: the files are the
    /// person's, and the session server knows nothing of a press.
    presses: Presses,
    /// The job that changes the files of an agent, and the jobs that make the moves of adapters that go on: a move does not hold up the other presses of the page, for
    /// its files are the adapters' and not the agent's.
    task: Option<Task<()>>,
    move_tasks: HashMap<welcome::Agent, Task<()>>,
    /// The look at the fetches of adapters that go on in the background (`fetch_watch`): there while one does.
    fetch_watch: Option<Task<()>>,
    /// The agent whose `Take out` was pressed once, with what taking Cursio out would change (`take_out_look`): the press after it does it, and `Cancel` lets it go. Nothing is written by the
    /// first press, so the lines are what a person reads before they say yes.
    looking: Option<(welcome::Agent, Vec<String>)>,
    /// The read of those files, away from the interface's thread.
    look_task: Option<Task<()>>,
    /// What the button of the line `Context breakdown` of omp's card would do, where it was pressed once and the press after it has not come (`setup_context_look`): whether it takes the
    /// extension out, and the lines that say what would change. Nothing is written by the first press.
    context_looking: Option<(bool, Vec<String>)>,
    /// The job that puts the extension in or takes it out.
    context_task: Option<Task<()>>,
}

impl SettingsView {
    pub(super) fn setup_places(&self) -> Places {
        self.setup.places.clone().unwrap_or_else(|| Places::current().beside(self.front.as_ref().map(|front| front.root.clone())))
    }

    /// For a picture, in a scripted run: the page takes the folders of the agents under this run's own home for the person's, so that the sheets that write in them open and write as they do
    /// in a window that is not a trial (a scripted run keeps its data apart, and they refuse there). Only a home that a scripted run made is taken, for nothing else is safe to write in.
    #[cfg(feature = "offscreen")]
    pub fn stage_agent_folders(&mut self) -> bool {
        let Some(home) = crate::os_paths::home_var().map(std::path::PathBuf::from) else { return false };
        let words = home.to_string_lossy();
        if !(words.contains("/cursio-shot") || words.contains("/cursio-rr.")) {
            return false;
        }
        self.setup.places = Some(Places::under(&home));
        true
    }

    /// A test's clock for what a press came to: the page keeps it for ten minutes, and a test does not wait for them.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn setup_age(&mut self, by: Duration) {
        self.setup.presses.age(by);
    }

    /// How many presses started a job since the window opened, in a test: a press that joins another one starts none.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn setup_started(&self) -> usize {
        self.setup.presses.began()
    }

    /// A press of the card's own button that is half way, in a test: it has begun, its job has put the files in or is putting them, and the page has not been told that it ended (the
    /// moments between the job's last file and its end, which a press is never seen in by a test that runs it to its end).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn setup_halfway(&mut self, agent: welcome::Agent, press: Press) {
        let now = self.setup.presses.now();
        assert_eq!(self.setup.presses.begin(agent, press, None, now), Begin::Started, "the press begins");
    }

    /// What the end of that job tells the page, as `change_files` does when it ends: the facts of the page are read after it, which a test says by looking again.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn setup_ended(&mut self, agent: welcome::Agent, press: Press, course: Course) {
        let now = self.setup.presses.now();
        self.setup.presses.end(agent, press, course, now);
    }

    /// The page is opened: what a press came to more than ten minutes ago is let go. What it came to since stays (the owner's A741: a press, a visit to another page
    /// and back, and the answer was gone), and a press that goes on is never let go: its row goes on saying so.
    pub(super) fn setup_forget(&mut self) {
        let now = self.setup.presses.now();
        self.setup.presses.forget(now);
    }

    /// The facts of the page were read again: what a press said when it ended gives way to them (`press::Record::fresh`).
    pub(super) fn setup_facts_read(&mut self) {
        self.setup.presses.facts_read();
    }

    /// Whether the card's Set up of this agent has begun and the facts of the page were not read again since: they are of the files as they were before it (`press::Presses::set_up_unread`).
    pub(super) fn setup_unread(&self, agent: welcome::Agent) -> bool {
        self.setup.presses.set_up_unread(agent)
    }

    /// The row of an agent as the person is told it: its state, whether it can be set up and how far that has gone, and how it opens.
    pub(super) fn line_for(&self, entry: &Entry, state: &State, busy: bool, places: &Places) -> Line {
        line_of(entry, state, busy, opens_as(&self.config, entry), &|agent| places.look(agent))
    }

    /// Whether this agent's files are being changed now, and to what (`true` is Set up, `false` is Take out): its row says so in place of
    /// its word until the change is over, and has no button meanwhile.
    pub(super) fn setup_busy(&self, agent: welcome::Agent) -> Option<bool> {
        self.setup.presses.files_going_of(agent).map(|press| press != Press::TakeOut)
    }

    /// Whether a press of the page is changing the files of an agent now: the sheet that takes Cursio out of every agent waits for it, so that two jobs never write one file.
    pub(super) fn setup_files_going(&self) -> bool {
        self.setup.presses.files_going().is_some()
    }

    /// The row's choice of how the agent opens, a Thread or the Terminal: Enter starts the first and Alt-Enter the other. It writes the
    /// keys that the old switch of how they start wrote (`acp_agents`, `own_screen_agents`) and, for an agent that has a card, the word that every door reads
    /// (`[agent_start.KEY] open_in`, `config_edit::open_in_change`): a tile of the new tab, the palette and a session open the agent as it says.
    pub(super) fn opens_choice(&self, id: &str, name: &str, thread: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let options: [(&'static str, bool); 2] = [(tr!("Thread"), true), (tr!("Terminal"), false)];
        let chosen = if thread { 0 } else { 1 };
        #[cfg(all(test, feature = "offscreen"))]
        options.iter().for_each(|(_, thread)| built(Pick::AcpAgent(name.to_string(), *thread)));
        let stem = format!("opens-{id}");
        let words = options
            .iter()
            .map(|(label, _)| {
                let slug = probe::slug(crate::i18n::source(label), || (*label).to_string());
                controls::Word { label: SharedString::from(*label), probe: format!("{stem}-{slug}"), tip: None }
            })
            .collect();
        let own = name.to_string();
        let this = cx.entity();
        let bar = controls::words_track(SharedString::from(stem.clone()), words, Some(chosen), theme, {
            let own = own.clone();
            move |ix, _, cx| {
                if let Some((_, thread)) = options.get(ix).filter(|_| ix != chosen) {
                    let pick = Pick::AcpAgent(own.clone(), *thread);
                    this.update(cx, |this, cx| this.pick(pick, cx));
                }
            }
        });
        let choice = self.stop_of(
            &stem,
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen, options.len(), event.is_held) else { return false };
                if let Some((_, thread)) = options.get(to).filter(|_| to != chosen) {
                    this.pick(Pick::AcpAgent(own.clone(), *thread), cx);
                }
                true
            },
            bar,
            cx,
        );
        // What the key does with the choice is said where the choice is, and not in the head of the list (P3-3).
        // The choice goes under its words where the card has not the room for the two side by side (300 points of window leave a card 170 wide).
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(controls::SM))
            .gap_y(px(4.0))
            .child(
                div()
                    .id(SharedString::from(format!("opens-as-{id}")))
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .tooltip(widgets::tip(tr!("Enter in the palette starts the agent this way"), Some(tr!("Alt-Enter starts the other")), None, theme))
                    .child(tr!("Opens as")),
            )
            .child(choice)
            .into_any_element()
    }

    /// Set up, or Take Cursio out of it, was pressed for an agent: its skill and its hooks are put in, or taken out, away from the
    /// interface's thread. Setting up also turns on the note that an agent is told at the start of a session, which is what the card that
    /// taught the agents did.
    pub(super) fn setup_change(&mut self, agent: welcome::Agent, on: bool, cx: &mut Context<Self>) {
        self.change_files(agent, if on { Doing::SetUp } else { Doing::TakeOut }, cx);
    }

    /// `Take out` was pressed: the files that taking Cursio out would change are read (nothing is written) and put under the line, and the press after it, which the line then offers,
    /// takes out (`setup_take_out_sure`). `Cancel` lets the look go (`setup_take_out_let_go`).
    pub(super) fn setup_take_out_look(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        let places = self.setup_places();
        self.setup.looking = None;
        self.setup.look_task = Some(cx.spawn(async move |this, cx| {
            let lines = cx.background_executor().spawn(async move { take_out_look(&places, agent) }).await;
            let _ = this.update(cx, |this, cx| {
                this.setup.looking = Some((agent, lines));
                this.setup.look_task = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The press after the look: Cursio is taken out of the agent, as far as it is Cursio's. What was looked at is let go with it.
    pub(super) fn setup_take_out_sure(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        self.setup.looking = None;
        self.setup_change(agent, false, cx);
    }

    /// `Cancel` after the look: nothing was changed, and nothing is.
    pub(super) fn setup_take_out_let_go(&mut self, cx: &mut Context<Self>) {
        self.setup.looking = None;
        cx.notify();
    }

    /// What taking Cursio out of this agent would change, where its `Take out` was pressed and the press after it has not come.
    pub(super) fn setup_looking(&self, agent: welcome::Agent) -> Option<&[String]> {
        self.setup.looking.as_ref().filter(|(looked, _)| *looked == agent).map(|(_, lines)| lines.as_slice())
    }

    /// The button of the line `Context breakdown` of omp's card was pressed once: what it would change is read (nothing is written) and put under the line, and the press after it does it
    /// (`setup_context_sure`). `Cancel` lets it go (`setup_context_let_go`). The words are what `cursio hooks install|uninstall omp --context --dry-run` says (`context::look`).
    pub(super) fn setup_context_look(&mut self, remove: bool, around: crate::plugins::omp_context::Around, cx: &mut Context<Self>) {
        let places = self.setup_places();
        self.setup.context_looking = Some((remove, context::look(&places, &around, remove)));
        cx.notify();
    }

    /// `Cancel` after that look: nothing was changed, and nothing is.
    pub(super) fn setup_context_let_go(&mut self, cx: &mut Context<Self>) {
        self.setup.context_looking = None;
        cx.notify();
    }

    /// What the button of the line `Context breakdown` would change, where it was pressed and the press after it has not come: whether it takes the extension out, and the lines.
    pub(super) fn setup_context_looking(&self) -> Option<(bool, &[String])> {
        self.setup.context_looking.as_ref().map(|(remove, lines)| (*remove, lines.as_slice()))
    }

    /// What the last press of the line `Context breakdown` of this agent is doing or came to, while the page keeps it (ten minutes after it ended).
    pub(super) fn setup_context_record(&self, agent: welcome::Agent) -> Option<&press::Record> {
        self.setup.presses.context(agent, self.setup.presses.now())
    }

    /// The press after the look: the extension is put in omp's folder, or taken out (`remove`), away from the interface's thread, and the line says what it came to (`context::change`). It is the
    /// same job as `cursio hooks install|uninstall omp --context` does, with the version of the omp that is here as the page knows it (`around`: nothing of omp is run for it). A second press while
    /// the job goes on joins it and starts none.
    pub(super) fn setup_context_sure(&mut self, agent: welcome::Agent, remove: bool, around: crate::plugins::omp_context::Around, cx: &mut Context<Self>) {
        self.setup.context_looking = None;
        let press = if remove { Press::ContextOut } else { Press::ContextIn };
        let now = self.setup.presses.now();
        if self.setup.presses.begin(agent, press, None, now) != Begin::Started {
            return;
        }
        let places = self.setup_places();
        self.setup.context_task = Some(cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { context::change(&places, &around, remove) }).await;
            let _ = this.update(cx, |this, cx| {
                let now = this.setup.presses.now();
                let course = match done {
                    Ok(note) => Course::Done(note),
                    Err(lines) => Course::Failed(lines),
                };
                this.setup.presses.end(agent, press, course, now);
                this.setup.context_task = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// `Install hooks` or `Install extension` of the line under a row was pressed: the hooks of the agent, or its extension, are put in and nothing
    /// else is done to it (`change_hooks_only`).
    pub(super) fn setup_hooks(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        self.change_files(agent, Doing::HooksOnly, cx);
    }

    /// The press asks to begin: it begins when no press changes any agent's files, and it JOINS the one that does for this agent (the same button pressed again, the
    /// head's Set up after the line's Install hooks): one job for the files, whatever the number of presses. A press for another agent's files waits for it, as it did
    /// (`press::Begin`).
    fn change_files(&mut self, agent: welcome::Agent, doing: Doing, cx: &mut Context<Self>) {
        let press = match doing {
            Doing::SetUp => Press::SetUp,
            Doing::TakeOut => Press::TakeOut,
            Doing::HooksOnly => Press::Hooks,
        };
        let now = self.setup.presses.now();
        if self.setup.presses.begin(agent, press, None, now) != Begin::Started {
            return;
        }
        let on = doing != Doing::TakeOut;
        let set_up = doing == Doing::SetUp;
        // Setting an agent up is putting it on: its adapter is put on this computer too, so that its first Thread does not wait for npm.
        if set_up {
            self.put_adapters_on(vec![VendorId::from(agent).spec().key], cx);
        }
        if set_up && !self.config.tell_agents && skill_agent(agent).is_some_and(Who::can_take_hint) {
            self.pick(Pick::TellAgents(true), cx);
        }
        let places = self.setup_places();
        let name_tabs = self.config.agents_name_tabs;
        self.setup.task = Some(cx.spawn(async move |this, cx| {
            let trouble = cx
                .background_executor()
                .spawn(async move {
                    let trouble = match doing {
                        Doing::HooksOnly => change_hooks_only(&places, agent),
                        Doing::SetUp | Doing::TakeOut => change(&places, agent, !on),
                    };
                    // A skill that is put in now says what the person's switch for naming tabs says (`build105`, t1).
                    if set_up && name_tabs {
                        let _ = places.library.follow_name_tabs(true);
                    }
                    trouble
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let said = failed_lines(agent, !on, trouble);
                let now = this.setup.presses.now();
                this.setup.presses.end(agent, press, if said.is_empty() { Course::Done(None) } else { Course::Failed(said) }, now);
                this.setup.task = None;
                // What the files say now: the line under the row is judged from them, and the hooks have just changed.
                this.catalogue_ask_health(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What went wrong the last time a button of this agent's row was pressed (Set up, Take out, Install hooks or Install extension, Move now), a title and then a line
    /// for each cause, for its panel: kept for ten minutes after it came, across a visit to another page, and let go when the agent is tried again.
    pub(super) fn setup_said(&self, agent: welcome::Agent) -> &[String] {
        self.setup.presses.said(agent, self.setup.presses.now())
    }

    /// Whether the last Set up of this agent failed and that is still kept: a row that offers Set up says so, and offers it again.
    pub(super) fn setup_set_up_failed(&self, agent: welcome::Agent) -> bool {
        self.setup.presses.set_up_failed(agent, self.setup.presses.now())
    }

    /// What the line under this agent's row tells of the press of its own buttons: the hooks or the extension that are being put in or were put in, or the move of the
    /// adapter that goes on or is done; the one that goes on first, else the one that ended last, while it is kept.
    pub(super) fn setup_told(&self, agent: welcome::Agent) -> Option<&press::Record> {
        self.setup.presses.told(agent, self.setup.presses.now())
    }

    /// The adapters of these agents (by the cards' keys) are put on this computer in the background, once each (`adapters::ahead`: one that goes on is joined and one that is in place is not
    /// made again), and the page looks at them go (`fetch_watch`).
    pub(super) fn put_adapters_on(&mut self, names: Vec<&'static str>, cx: &mut Context<Self>) {
        for name in &names {
            crate::adapters::install_in_background(name);
        }
        if !names.is_empty() {
            self.fetch_watch(cx);
        }
    }

    /// While a fetch of an adapter goes on in the background the page looks at it once a second: a row says `Setting up…` meanwhile (`row_working`), and the facts of the page are read again
    /// when the last of them ends, so that the row says how the agent stands then. A test has no clock to wait for.
    pub(super) fn fetch_watch(&mut self, cx: &mut Context<Self>) {
        let home = self.adapter_home();
        if cfg!(test) || self.setup.fetch_watch.is_some() || !crate::adapters::ahead::going_in(&home) {
            return;
        }
        self.setup.fetch_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let going = crate::adapters::ahead::going_in(&home);
                let alive = this.update(cx, |this, cx| {
                    if !going {
                        this.setup.fetch_watch = None;
                        this.catalogue_ask_health(cx);
                    }
                    cx.notify();
                });
                if !going || alive.is_err() {
                    break;
                }
            }
        }));
    }

    /// `Move now` of the line under a row was pressed: the adapter that this Cursio uses is put beside the one that is on this computer, away from the interface's
    /// thread and with no Thread needed (`adapters::move_to_pin`: no day's gate, and no wait after a failure that a start makes). The row says where it goes
    /// meanwhile (`Course::Going`) and then the version (`Course::Done`), or what stopped it (`Course::Failed`: the first cause under the row, all of them in its panel);
    /// a second press while it goes on joins it (`press::Begin::Joined`) and starts no second job.
    pub(super) fn setup_move(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        let Some(adapter) = crate::agents_health::adapter_of(VendorId::from(agent).spec()) else { return };
        let Some(pin) = adapter.pin.clone() else { return };
        let now = self.setup.presses.now();
        if self.setup.presses.begin(agent, Press::Move, Some(pin.clone()), now) != Begin::Started {
            return;
        }
        let place = self.adapter_place();
        self.setup.move_tasks.insert(
            agent,
            cx.spawn(async move |this, cx| {
                let moved = cx.background_executor().spawn(async move { crate::adapters::move_to_pin(&place, &adapter) }).await;
                let _ = this.update(cx, |this, cx| this.setup_moved(agent, &pin, moved, cx));
            }),
        );
        cx.notify();
    }

    /// The move of this agent's adapter ended: the version that is in place, or the words of what stopped it (the same ones that `cursio adapters update` prints,
    /// which went through `io_words::why` where an `io::Error` was behind them), with a title over them that says what could not be done and for which agent.
    fn setup_moved(&mut self, agent: welcome::Agent, pin: &str, moved: Result<String, crate::adapters::Failed>, cx: &mut Context<Self>) {
        self.setup.move_tasks.remove(&agent);
        let now = self.setup.presses.now();
        match moved {
            Ok(version) => self.setup.presses.end(agent, Press::Move, Course::Done(Some(version)), now),
            Err(why) => {
                let title = tr_f!("Cursio could not move the {} adapter to {pin}", agent.title(), pin = pin);
                self.setup.presses.end(agent, Press::Move, Course::Failed(vec![title, format!("{}: {why}", agent.title())]), now);
            }
        }
        // What the files say now: the line under the row is judged from them, and the adapter has just changed.
        self.catalogue_ask_health(cx);
        cx.notify();
    }

    /// The page is opened: this computer's session server is asked, off this thread, which panes have told it how they stand and how long ago
    /// (`heard_by_agent`). A window test asks nothing and says what the server would (`heard_stand_in`).
    pub(super) fn heard_ask(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        self.setup._heard = Some(cx.spawn(async move |this, cx| {
            let panes = cx.background_executor().spawn(async move { heard_panes() }).await;
            let _ = this.update(cx, |this, cx| {
                this.setup.heard = heard_by_agent(&panes);
                this.setup.heard_at = Some(Instant::now());
                cx.notify();
            });
        }));
    }

    /// What the row of this agent says of whether Cursio has heard it: the agent is the row's by its name (as the page knows which of the first
    /// screen's agents a row is), never one of the person's own and never one that is not here, and, where it was not heard, only one that is used in a Terminal tab (`heard_said`). The age is what the
    /// server said when it was asked and the time since: a row that stays open does not say `just now` for ever.
    pub(super) fn agent_heard(&self, entry: &Entry, stand: Stand) -> Option<String> {
        if entry.own || stand == Stand::NotInstalled {
            return None;
        }
        let agent = VendorId::from(follows(entry)?);
        let since = self.setup.heard_at.map_or(Duration::ZERO, |at| at.elapsed());
        heard_said(self.setup.heard.get(&agent).map(|ago| *ago + since), in_terminal(entry, opens_as(&self.config, entry)))
    }

    /// A test's answer of the server: who was heard and how long ago, as `heard_ask` would have set it a moment ago.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn heard_stand_in(&mut self, heard: HashMap<VendorId, Duration>) {
        self.setup.heard = heard;
        self.setup.heard_at = Some(Instant::now());
    }

    /// What the rows of the list say, for the scripts: the agents that are listed, how each opens, and how far each is set up.
    pub(super) fn agents_describe(&self) -> String {
        if self.page != Page::Agents {
            return String::new();
        }
        let places = self.setup_places();
        let mut out = String::new();
        for entry in self.catalogue_shown() {
            let line = self.line_for(entry, &self.catalogue_state(&entry.id), self.catalogue_busy(&entry.id), &places);
            let opens = match line.opens {
                // words-allow: The dump of the Agents page that scripts read (describe): its lines are names, and "opens as a thread" is what the scripts look for
                Some(true) => "a thread",
                Some(false) => "the terminal",
                None => "one way",
            };
            let setup = match &line.setup {
                Setup::Nothing => "nothing to set up".to_string(),
                Setup::On => "on".to_string(),
                Setup::Off => "off".to_string(),
                Setup::Part(missing) => format!("partly, missing {}", missing.join(", ")),
                Setup::Left(why) => format!("left alone, {why}"),
            };
            out.push_str(&format!("  agent {}: {}; opens as {opens}; set up {setup}\n", entry.id, line.status));
            // The model that is chosen for small jobs, only where one is (the choice is in the panel: `small_job_model`).
            if let Some(vendor) = crate::vendors::by_name(&entry.name)
                && let Some(set) = self.config.small_job_model_of(vendor.spec().key)
            {
                let unused = crate::small_jobs::not_used_words(vendor.spec().key, &entry.name, set).is_some();
                out.push_str(&format!("    small jobs: {set}{}\n", if unused { " (not used now)" } else { "" }));
            }
            for said in line.follows.map(|agent| self.setup_said(agent)).unwrap_or_default() {
                out.push_str(&format!("    set up said: {said}\n"));
            }
        }
        out
    }
}
