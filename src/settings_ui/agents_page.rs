//! What the one list of the Agents page knows of an agent beyond the catalogue: whether Cursio can set it up, how far that has gone, and
//! what the row's two controls do. A row has a switch, Set up, that puts in place together the two things Cursio can give an agent: its
//! hooks (they tell Cursio when the agent works, waits or asks) and the `cursio` skill (it tells the agent how to start and ask other
//! agents with Cursio). Turned off, the switch takes both out again, and only what is Cursio's. A row also has a choice of how the agent
//! opens, a Thread or the Terminal, for an agent that has both.
//!
//! Four places of the page used to speak of agents, each in its own words: the row that opened the welcome, the card that taught the
//! agents about Cursio, the switches of how a thread opens and the list of thread agents. What each did, the row does: `welcome::set_up`
//! and `take_out` and `teach_page::teach_apply` are what the switch calls, and `Pick::AcpAgent` is what the choice writes.
//!
//! The decisions are plain functions of facts (`can_of`, `setup_of`, `setup_words`, `line_of`) so that a table can test them; the files
//! are read and written through `Places`, which a test points at a folder of its own so that nothing of a real agent is touched.

use super::teach_page::{SKILL, teach_apply};
use super::*;
use crate::catalogue::{Entry, State};
use crate::library::{Agent as Who, Folders, Library, State as Has};
use crate::welcome::Standing as Hooks;
use crate::{library_skills, plugins};
use std::path::PathBuf;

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
    welcome::Agent::ALL.into_iter().find(|agent| agent.title() == entry.name)
}

/// The agent of the library that reads skills and is this one, if there is one.
fn skill_agent(agent: welcome::Agent) -> Option<Who> {
    Who::try_from(crate::vendors::VendorId::from(agent)).ok().filter(|who| who.has_skills())
}

/// What can be put into this agent: omp tells Cursio how it is by itself, so it has a skill and no hooks; Gemini, Grok and dsh have hooks
/// and no folder of skills.
pub(super) fn can_of(agent: welcome::Agent) -> Can {
    Can { hooks: agent != welcome::Agent::Omp, skill: skill_agent(agent).is_some() }
}

/// How an agent stands with each of the two, as its files say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Look {
    /// None where the agent can have no hooks.
    pub hooks: Option<Hooks>,
    /// None where the agent has no skills folder.
    pub skill: Option<Has>,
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
        Some(Hooks::Absent | Hooks::Open) => missing.push("status"),
        Some(Hooks::Some(..)) => {
            present = true;
            missing.push("part of the status");
        }
        Some(Hooks::Untrusted) => {
            present = true;
            missing.push("trust for the status");
        }
        Some(Hooks::Old) => {
            present = true;
            missing.push("the newer extension");
        }
        Some(Hooks::Trouble(why)) => left = Some(why.clone()),
    }
    match &look.skill {
        None => {}
        Some(Has::Installed) => present = true,
        Some(Has::Not) => missing.push("skill"),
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
/// A row says only how the agent stands: what the switch does is said once, in the head of the list (P3-6 of the third audit).
pub(super) fn setup_words(can: Can, setup: &Setup) -> Option<(String, bool)> {
    let both = (can.hooks, can.skill);
    if both == (false, false) {
        return None;
    }
    // What it lacks, so that a person is told why there is one of the two only.
    let lacks = match both {
        (true, false) => " No skill to teach.",
        (false, true) => " It tells Cursio its status by itself.",
        _ => "",
    };
    match setup {
        Setup::Nothing => None,
        Setup::On => Some((format!("Set up.{lacks}"), false)),
        Setup::Off => Some((format!("Not set up.{lacks}"), false)),
        Setup::Part(missing) => Some((format!("Partly set up. Missing: {}.", missing.join(", ")), true)),
        Setup::Left(why) => Some((format!("Left alone: {why}"), true)),
    }
}

/// What a row is, as far as the person is told: decided here from facts, and drawn by `catalogue_row`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    /// The word of the chip: what the agent's state is called.
    pub status: &'static str,
    /// The agent of the first run that the row can set up: none for one that is not here, or that the first run does not know.
    pub follows: Option<welcome::Agent>,
    /// How far it is set up.
    pub setup: Setup,
    /// Whether the switch is drawn, and where it stands: on when all that it can have is in place, else off (turning it on finishes it).
    pub switch: Option<bool>,
    /// How it opens, where it can open both ways: `Some(true)` is a Thread.
    pub opens: Option<bool>,
}

/// The word that tells how an agent stands: what Check learned, or that it is being asked now.
pub(super) fn status_of(state: &State, busy: bool) -> &'static str {
    if busy { "checking\u{2026}" } else { state.word() }
}

/// What a row is. `thread` is how the config has the agent open (a Thread, where it asks for one), `both` whether it can open both
/// ways, and `look` how an agent of the first run stands, which is asked only for an agent that is here and can be set up.
pub(super) fn line_of(entry: &Entry, state: &State, busy: bool, thread: bool, both: bool, look: &dyn Fn(welcome::Agent) -> Look) -> Line {
    let follows = follows(entry).filter(|_| *state != State::NotFound);
    let setup = follows.map_or(Setup::Nothing, |agent| setup_of(&look(agent)));
    Line {
        status: status_of(state, busy),
        follows,
        switch: (setup != Setup::Nothing).then_some(setup == Setup::On),
        setup,
        opens: both.then_some(thread),
    }
}

/// Where the files of the agents are read and written. A test gives it a folder of its own: Grok and dsh keep theirs where `Folders`
/// has no place for them, and the extension of pi and OpenCode can only be written where the real ones are, which a throwaway home never does.
#[derive(Clone)]
pub(crate) struct Places {
    pub library: Library,
    pub folders: Folders,
    /// A throwaway home: where Grok keeps its files, and dsh. None is this person's computer.
    throwaway: Option<(PathBuf, PathBuf)>,
}

impl Places {
    /// This person's computer: where each agent keeps its things, as the environment says.
    pub(crate) fn current() -> Places {
        Places { library: Library::current(), folders: Folders::current(), throwaway: None }
    }

    /// A home of a test's own, with a library of its own in it.
    #[cfg(test)]
    pub(crate) fn under(home: &std::path::Path) -> Places {
        let kept = |agent: welcome::Agent| agent.spec().default_home_in(home);
        Places {
            library: Library::at(home.join("library")),
            folders: Folders::under(home),
            throwaway: Some((kept(welcome::Agent::Grok), kept(welcome::Agent::Dsh))),
        }
    }

    /// The folder of an agent that is not asked of `Folders`: Grok's and dsh's, in a throwaway home.
    fn kept(&self, agent: welcome::Agent) -> Option<&std::path::Path> {
        let (grok, dsh) = self.throwaway.as_ref()?;
        match agent {
            welcome::Agent::Grok => Some(grok),
            welcome::Agent::Dsh => Some(dsh),
            _ => None,
        }
    }

    /// How an agent's hooks stand. This person's computer is read as the first run reads it.
    fn hooks(&self, agent: welcome::Agent) -> Hooks {
        if self.throwaway.is_none() {
            return welcome::standing_running(agent);
        }
        let folder = match self.kept(agent) {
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

    /// How an agent stands with the hooks and the skill.
    pub(super) fn look(&self, agent: welcome::Agent) -> Look {
        let can = can_of(agent);
        let skill = skill_agent(agent)
            .and_then(|who| self.folders.skills_dir(who))
            .map(|dir| library_skills::state_in(&self.library, &dir, SKILL));
        Look { hooks: can.hooks.then(|| self.hooks(agent)), skill }
    }

    /// Puts the hooks in, or takes them out: what was said, and what went wrong. A throwaway home has no extension written for pi and
    /// OpenCode: their files are where only the real folder is.
    fn change_hooks(&self, agent: welcome::Agent, remove: bool) -> (Vec<String>, Option<String>) {
        if self.throwaway.is_none() {
            return if remove { welcome::take_out(agent) } else { welcome::set_up(agent) };
        }
        let verb = if remove { "uninstall" } else { "install" };
        match (self.kept(agent), Who::try_from(crate::vendors::VendorId::from(agent))) {
            (Some(folder), _) => crate::install::change_in_folder(verb, agent.spec().key, folder),
            (None, Ok(who)) if plugins::Which::from_word(agent.spec().key).is_none() => {
                crate::install::change_in_folder(verb, agent.spec().key, self.folders.folder(who))
            }
            _ => (Vec::new(), None),
        }
    }
}

/// What the Set up switch does for one agent, or what turning it off does (`remove`): the skill is linked or unlinked, and the hooks are put
/// in or taken out, each only as far as they are Cursio's. What went wrong, a line each; what went well is read from the files afterwards.
pub(crate) fn change(places: &Places, agent: welcome::Agent, remove: bool) -> Vec<String> {
    let mut trouble: Vec<String> = Vec::new();
    if let Some(who) = skill_agent(agent) {
        // An agent that is here may not have made its folder yet: the first run makes it too, and the skill is linked into it.
        if !remove {
            let _ = std::fs::create_dir_all(places.folders.folder(who));
        }
        trouble.extend(teach_apply(&places.library, &places.folders, remove, &[who]).into_iter().filter(|(_, bad)| *bad).map(|(line, _)| line));
    }
    if can_of(agent).hooks {
        let (_, problem) = places.change_hooks(agent, remove);
        trouble.extend(problem.map(|problem| format!("{}: {problem}", agent.title())));
    }
    trouble
}

/// What the switches of the list remember between frames.
#[derive(Default)]
pub(super) struct SetUp {
    /// Test override: where the files are, so that a window test never touches this person's home.
    pub(super) places: Option<Places>,
    /// The agent whose files are being changed, and what its switch was turned to: it shows that until the change is over, and no other
    /// switch is heard meanwhile.
    busy: Option<(welcome::Agent, bool)>,
    /// What went wrong when an agent's switch was last turned, a line each, until the page is opened again or the switch is turned again.
    said: HashMap<welcome::Agent, Vec<String>>,
    task: Option<Task<()>>,
}

impl SettingsView {
    pub(super) fn setup_places(&self) -> Places {
        self.setup.places.clone().unwrap_or_else(Places::current)
    }

    /// The page is opened: what the last change said is let go.
    pub(super) fn setup_forget(&mut self) {
        if self.setup.busy.is_none() {
            self.setup.said.clear();
        }
    }

    /// The row of an agent as the person is told it: its state, whether it can be set up and how far that has gone, and how it opens.
    pub(super) fn line_for(&self, entry: &Entry, state: &State, busy: bool, places: &Places) -> Line {
        let both = agents::both_ways().contains(&entry.name.as_str());
        let thread = agents::starts_as_chat(&self.config, &entry.name);
        let mut line = line_of(entry, state, busy, thread, both, &|agent| places.look(agent));
        // The switch shows what it was turned to while the files are being changed.
        if let (Some(agent), Some(shown)) = (line.follows, line.switch.as_mut())
            && let Some((changing, now)) = self.setup.busy
            && changing == agent
        {
            *shown = now;
        }
        line
    }

    /// The row's Set up switch, with its word: a press on the word flips it, as the row of a switch does.
    pub(super) fn setup_switch(&self, id: &str, agent: welcome::Agent, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("setup-{id}");
        let switch = self.switched(
            ElementId::from(SharedString::from(name.clone())),
            name,
            on,
            move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.setup_change(agent, now, cx),
            cx,
        );
        let flip = switch.flip.clone();
        div()
            .id(SharedString::from(format!("setup-cluster-{id}")))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .cursor_pointer()
            .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("Set up"))
            .child(switch)
            .into_any_element()
    }

    /// The row's choice of how the agent opens, a Thread or the Terminal: Enter starts the first and Alt-Enter the other. It writes the
    /// key that the switch of how they start wrote, `acp_agents`.
    pub(super) fn opens_choice(&self, id: &str, name: &str, thread: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let options: [(&'static str, bool); 2] = [("Thread", true), ("Terminal", false)];
        let chosen = if thread { 0 } else { 1 };
        #[cfg(all(test, feature = "offscreen"))]
        options.iter().for_each(|(_, thread)| built(Pick::AcpAgent(name.to_string(), *thread)));
        let stem = format!("opens-{id}");
        let tabs = options.iter().map(|(label, _)| {
            let slug = probe::slug(label, || (*label).to_string());
            let probe_name = format!("{stem}-{slug}");
            named(Tab::new().label(SharedString::from(*label)), move || probe_name)
        });
        let own = name.to_string();
        let bar = TabBar::new(SharedString::from(stem.clone()))
            .segmented()
            .with_size(Size::Small)
            .selected_index(chosen)
            .on_click(cx.listener({
                let own = own.clone();
                move |this, ix: &usize, _, cx| {
                    if let Some((_, thread)) = options.get(*ix).filter(|_| *ix != chosen) {
                        this.pick(Pick::AcpAgent(own.clone(), *thread), cx);
                    }
                }
            }))
            .children(tabs);
        let choice = self.stop_of(
            &stem,
            controls::RADIUS_CARD,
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
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(
                div()
                    .id(SharedString::from(format!("opens-as-{id}")))
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .tooltip(widgets::tip("Enter in the palette starts the agent this way", Some("Alt-Enter starts the other"), None, theme))
                    .child("Opens as"),
            )
            .child(choice)
            .into_any_element()
    }

    /// The Set up switch of an agent was turned: its skill and its hooks are put in, or taken out, away from the interface's thread. Turning
    /// it on also turns on the note that an agent is told at the start of a session, which is what the card that taught the agents did.
    pub(super) fn setup_change(&mut self, agent: welcome::Agent, on: bool, cx: &mut Context<Self>) {
        if self.setup.busy.is_some() {
            return;
        }
        if on && !self.config.tell_agents && skill_agent(agent).is_some_and(Who::can_take_hint) {
            self.pick(Pick::TellAgents(true), cx);
        }
        let places = self.setup_places();
        self.setup.busy = Some((agent, on));
        self.setup.said.remove(&agent);
        self.setup.task = Some(cx.spawn(async move |this, cx| {
            let trouble = cx.background_executor().spawn(async move { change(&places, agent, !on) }).await;
            let _ = this.update(cx, |this, cx| {
                if !trouble.is_empty() {
                    this.setup.said.insert(agent, trouble);
                }
                this.setup.busy = None;
                this.setup.task = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What went wrong the last time this agent's switch was turned, for its row.
    pub(super) fn setup_said(&self, agent: welcome::Agent) -> &[String] {
        self.setup.said.get(&agent).map_or(&[], Vec::as_slice)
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
            let setup = match (&line.setup, line.switch) {
                (Setup::Nothing, _) => "nothing to set up".to_string(),
                (Setup::On, _) => "on".to_string(),
                (Setup::Off, _) => "off".to_string(),
                (Setup::Part(missing), _) => format!("partly, missing {}", missing.join(", ")),
                (Setup::Left(why), _) => format!("left alone, {why}"),
            };
            out.push_str(&format!("  agent {}: {}; opens as {opens}; set up {setup}\n", entry.id, line.status));
            for said in line.follows.map(|agent| self.setup_said(agent)).unwrap_or_default() {
                out.push_str(&format!("    set up said: {said}\n"));
            }
        }
        out
    }
}
