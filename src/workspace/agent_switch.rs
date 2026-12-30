//! The Thread comes first (`build77_thread_first`). A new tab is the page of tiles (`start_tab.rs`) over a Thread unless the config says `new_tab = "terminal"`, and the
//! agent is chosen on the page, not typed in a shell before it.
//!
//! This file has what a new tab opens and which agent a new Thread takes (the first item): the agent that was used last in the project, else
//! the one used last anywhere (`design28_new_tab_choice`: a folder with no memory of its own takes what the person used last in any window), else
//! the one the config names, else the first that is ready. The Thread is a Thread from its first frame: the pane is given its conversation
//! (`Terminal::seed_chat_meta`) in the same turn that makes it, so that the window never shows the pane's shell, or the start line typed in
//! it, for a frame. Where no agent is found the Thread opens with no agent (`ChatLog::agentless`) and its room says so.

mod launch;
mod pending;
mod recovery;
#[cfg(all(test, feature = "offscreen"))]
mod recovery_tests;
#[cfg(test)]
mod account_tests;

use super::handoff::{chat_is_working, unsent_brief_words};
use super::handoff_preview::Then;
use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::chat;
use crate::chat_states::continue_with::{self, Candidate, Next, Ready};
use crate::chat_ui::agent_list::{self, AgentList, AgentRow, PickAgent};
use crate::chat_ui::carried::CONTINUED;
use crate::chat_ui::handoff_preview::Switch;
use crate::chat_ui::handoff_request::Request;
use crate::config::{AgentMenu, NewTabOpens};
use crate::controls::{no_agent_found_line, AgentKind, Host};
use crate::handoff::back::{self, Why};
use crate::handoff::{self, Brief, HandoffMode, Origin, Where};
use super::return_trip::{self, Trip};
use crate::sessions::Product;
use crate::assistants::{boundary::Cleared, id::{AssistantId, ProjectId}, record::{Assistant, Seat}, store::Store as BotStore};
use super::assistant_toolbox::access;

/// The provider chosen for a switch can differ from the Bot's default seat.
/// Both the seat and the checked Project must survive a background install.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct BotSkills {
    id: AssistantId,
    seat: Seat,
    cleared: Cleared,
    provider: String,
    policy: Result<access::Policy, ()>,
}

impl BotSkills {
    pub(super) fn for_project(one: &Assistant, project: &ProjectId, folder: &Path, provider: &str) -> Option<Self> {
        let cleared = one.check_use("", folder).ok()?;
        if &cleared.project != project { return None }
        Some(Self { id: one.id.clone(), seat: one.talks.clone(), cleared, provider: provider.to_owned(),
            policy: access::blocked(one.id.as_str()) })
    }

    fn install(&self, store: &BotStore) -> Result<(), String> {
        let snapshot = store.inspect();
        let one = snapshot.get(&self.id).filter(|one| crate::assistants::opening::readable(&snapshot)
            && one.talks == self.seat && one.check_use("", &self.cleared.folder).as_ref() == Ok(&self.cleared))
            .ok_or_else(|| tr!("Check the assistant's agent and Project, then try again.").to_owned())?;
        super::assistant_space::install_skills(store, one, &self.cleared.root, &self.provider)
    }

    pub(super) fn prepare(&self, store: BotStore, window: &Window, cx: &Context<Workspace>) -> gpui_kit::Task<bool> {
        use gpui_kit::{PromptButton, PromptLevel};
        let launch = self.clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let (job, store) = (launch.clone(), store.clone());
                let result = cx.background_executor().spawn(async move { job.install(&store) }).await;
                let Err(why) = result else { return true };
                let Ok(answer) = this.update_in(cx, |_, window, cx| {
                    window.prompt(PromptLevel::Warning, tr!("Check skills in assistant settings"), Some(&why),
                        &[PromptButton::new(tr!("Retry")), PromptButton::cancel(tr!("Cancel"))], cx)
                }) else { return false };
                if !matches!(answer.await, Ok(0)) { return false }
            }
        })
    }
}

#[cfg(test)]
mod skill_tests {
    use super::*;
    use crate::assistants::sheet::allow;
    use crate::testkit::assistants::personal;
    use crate::atomic_file;
    use std::fs;

    #[test]
    fn switch_and_room_install_for_the_selected_provider_before_the_first_read() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "bot-launch").unwrap().canonicalize().unwrap();
        let store = BotStore::at(home.join("assistants.json"));
        let id = store.create(personal("Reader")).unwrap();
        let project = home.join("project");
        fs::create_dir(&project).unwrap();
        allow(&store, &id, &project).unwrap();
        let people = store.read();
        let one = people.get(&id).unwrap();
        let key = &one.allowed[0].project;
        let skills = crate::assistant_skills::home::Home::new(&store, &id, &one.name);
        skills.save("review", "first").unwrap();
        let switch = BotSkills::for_project(one, key, &project, "codex").unwrap();
        let room = BotSkills::for_project(one, key, &project, &one.talks.agent).unwrap();
        let read_once = |launch: &BotSkills, path: &str| {
            launch.install(&store)?;
            Ok::<_, String>(fs::read_to_string(project.join(path)).unwrap())
        };
        assert_eq!(read_once(&switch, ".codex/skills/review/SKILL.md").unwrap(), "first");
        assert!(!project.join(".claude").exists());
        skills.save("review", "second").unwrap();
        assert_eq!(read_once(&room, ".claude/skills/review/SKILL.md").unwrap(), "second");
        let local = project.join(".claude/skills/extra/SKILL.md");
        fs::create_dir(local.parent().unwrap()).unwrap();
        atomic_file::write(&local, b"local", atomic_file::PRIVATE).unwrap();
        skills.save("extra", "third").unwrap();
        assert!(room.install(&store).is_err());
        assert_eq!(fs::read_to_string(local).unwrap(), "local");
        assert!(BotSkills::for_project(one, key, &home, "codex").is_none());
        store.revoke_project(&id, one.revision, key).unwrap();
        assert!(switch.install(&store).is_err());
        fs::remove_dir_all(home).unwrap();
    }
}

/// What the line says when an agent chosen in the list of a Thread is not installed here: that it is not, and the way on. Where the card knows a line
/// that installs it, the line is copied (nothing is run) and a person pastes it in a Terminal; where it knows none, the Agents page of Settings is the place
/// that lists what Cursio can find, and the agent's own page says how to get it.
pub(super) fn agent_missing_words(name: &str, install: Option<&str>) -> String {
    match install {
        Some(line) => crate::io_words::with_next(
            &tr_f!("{name} is not installed", name = name),
            &tr_f!("The line that installs it is copied; paste it in a Terminal, then choose {name} again: {line}", name = name, line = line),
        ),
        None => crate::io_words::with_next(
            &tr_f!("{name} is not installed, and Cursio does not know a line that installs it", name = name),
            tr!("Install it the way its own page says, then choose it again; Settings, Agents lists the agents that Cursio can find"),
        ),
    }
}

/// How many projects the memory of the last agent keeps.
pub(super) const MOST: usize = 40;

/// How long the tiles of the page trust what they found of the agents (`StartKept`). The quick look at one agent
/// (`catalogue::standing`) is a few `stat` calls for each of its programs in each folder of the path, about two milliseconds for the whole
/// catalogue, and the tiles are asked for at every frame. A program that was installed, or a sign-in that was checked, shows in the tiles within this time.
const START_KEEPS: Duration = Duration::from_millis(1000);

/// Which tile of the page is lit (`Workspace::start_rows`).
#[derive(Clone, Copy)]
enum Lit<'a> {
    /// The agent that the Thread of the page is with (the name it tells).
    Thread(&'a str),
    /// The agent that a new tab would take in a folder where the project's last agent is `last` (`agent_for_new_thread`).
    NewTab { last: Option<&'a str> },
    /// No agent: the Terminal is the lit tile (the page of a split of a Terminal, `start_tab::split_terminal_page`).
    Shell,
}

/// The catalogue and how each agent of it stood when the page's tiles last looked (`Workspace::start_rows`, `START_KEEPS`).
#[derive(Default)]
pub(super) struct StartKept {
    /// When the look was made; none before the first one.
    at: Option<Instant>,
    merged: catalogue::Merged,
    /// How each entry of `merged` stood, in its order.
    states: Vec<catalogue::State>,
    /// The agents whose own screen can be started here, each with its line (`Workspace::screen_lines`): what a tile offers as its second action.
    screens: Vec<(String, String)>,
}

impl StartKept {
    /// How the entry with this id and name stood when the look was made: not found where the look has no such entry.
    fn state_of(&self, id: &str, name: &str) -> catalogue::State {
        let place = self.merged.entries.iter().position(|one| one.id == id && one.name == name);
        place.map_or(catalogue::State::NotFound, |place| self.states[place].clone())
    }

    /// Makes the look `by` older, for a test that is not to wait a second for the row to look again.
    #[cfg(test)]
    pub(super) fn age(&mut self, by: Duration) {
        self.at = self.at.and_then(|at| at.checked_sub(by));
    }
}

/// The agent that a Thread was last started or switched to in each project, the latest first: a new Thread in a project takes it. A project
/// is its root folder as the window knows it (`Found::root`), an agent is its id in the catalogue (`catalogue::Entry::id`). It is kept in
/// the saved layout (`State::project_agents`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct LastAgents {
    list: Vec<(String, String)>,
}

impl LastAgents {
    /// What was kept: each project once (the latest of its rows), a row that names no project or no agent left out, and no more than are kept.
    pub(super) fn from_saved(saved: &[(String, String)]) -> LastAgents {
        let mut list: Vec<(String, String)> = Vec::new();
        for (project, agent) in saved {
            let (project, agent) = (project.trim(), agent.trim());
            if project.is_empty() || agent.is_empty() || list.iter().any(|(kept, _)| kept == project) {
                continue;
            }
            list.push((project.to_string(), agent.to_string()));
        }
        list.truncate(MOST);
        LastAgents { list }
    }

    /// What is saved: the rows as they stand.
    pub(super) fn saved(&self) -> Vec<(String, String)> {
        self.list.clone()
    }

    /// The agent that was used last in a project, by its id.
    pub(super) fn of(&self, project: &Path) -> Option<&str> {
        let key = project.to_string_lossy();
        self.list.iter().find(|(kept, _)| *kept == key).map(|(_, agent)| agent.as_str())
    }

    /// The agent that was used last anywhere, in any project or window, by its id: the list is kept latest first, so it is the first row. No new
    /// state: a folder that has no memory of its own takes it (`agent_for_new_thread`), so that a person who chose Codex once does not meet the
    /// first agent of the catalogue again in the next folder or the next window.
    pub(super) fn latest(&self) -> Option<&str> {
        self.list.first().map(|(_, agent)| agent.as_str())
    }

    /// Notes that `agent` is the one used last in `project`. Whether anything changed is the answer: the same agent said again is no change.
    pub(super) fn note(&mut self, project: &Path, agent: &str) -> bool {
        let (key, agent) = (project.to_string_lossy().into_owned(), agent.trim());
        if key.is_empty() || agent.is_empty() {
            return false;
        }
        if self.list.first().is_some_and(|(kept, was)| *kept == key && was == agent) {
            return false;
        }
        self.list.retain(|(kept, _)| *kept != key);
        self.list.insert(0, (key, agent.to_string()));
        self.list.truncate(MOST);
        true
    }
}

/// Whether an agent of `entries` can be started with no sign-in to do. While there is one, an agent that asks for a sign-in (`State::NeedsSignIn`) stands aside wherever
/// the agent of a Thread that is about to start is chosen (`agent_for_new_thread`, and the split of a Thread whose own agent asks, `start_tab::split_page_beside`): the Thread
/// opened for it would meet the same card again. One rule for both, so that the two cannot part.
pub(super) fn has_spare_agent(entries: &[catalogue::Entry], state_of: &dyn Fn(&catalogue::Entry) -> catalogue::State) -> bool {
    entries.iter().filter(|entry| entry.kind == EntryKind::Acp).any(|entry| {
        let state = state_of(entry);
        state.can_start() && state != catalogue::State::NeedsSignIn
    })
}

/// The agent that a new Thread takes: the one used last in the project (`last`), when it is in the catalogue, speaks ACP and can still be started;
/// else the one used last anywhere (`anywhere`, `LastAgents::latest`: a project that has no memory takes what the person used last in any window,
/// and not the first of the list, which was nowhere on the screen), under the same condition; else the one the config names (`default_chat_agent`);
/// else the first that is ready, and else the first that is found (the order of `catalogue::default_of`). An agent that cannot be started is skipped at every step,
/// and the rule goes on to the next. None where no agent can be started.
///
/// An agent that asks for a sign-in (`State::NeedsSignIn`: a check found it so, or a Thread of it in this window showed the card that says it and the agent has said nothing
/// since, `Workspace::signed_out_here`) is passed over by the two steps of memory and by the last step too, while another agent can be started: the Thread that was
/// opened for it would meet the same card again, tab after tab. The agent that the config names is still taken, and so is one that is all there is.
pub(super) fn agent_for_new_thread<'a>(
    entries: &'a [catalogue::Entry],
    named: Option<&str>,
    last: Option<&str>,
    anywhere: Option<&str>,
    state_of: &dyn Fn(&catalogue::Entry) -> catalogue::State,
) -> Option<&'a catalogue::Entry> {
    let usable = |entry: &&catalogue::Entry| entry.kind == EntryKind::Acp && state_of(entry).can_start();
    let asks = |entry: &catalogue::Entry| state_of(entry) == catalogue::State::NeedsSignIn;
    // Another agent can be started with no sign-in to do: then the one that asks for it stands aside.
    let spare = has_spare_agent(entries, state_of);
    let wanted = |entry: &&catalogue::Entry| usable(entry) && !(spare && asks(entry));
    [last, anywhere]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .find_map(|id| entries.iter().filter(wanted).find(|entry| entry.id == id))
        .or_else(|| entries.iter().filter(usable).find(|entry| catalogue::is_default(entry, named)))
        .or_else(|| entries.iter().filter(wanted).min_by_key(|entry| state_of(entry).rank()))
}

/// How an agent stands for the choice of a new Thread's agent: as the quick look found (`seen`), but an agent that is in `signed_out` (`Workspace::signed_out_here`, what the
/// window remembers of the agents that asked to sign in, `sign_in_memory.rs`) asks for a sign-in whatever the look found, so long as it can be started at all.
pub(super) fn as_asked(entry: &catalogue::Entry, seen: catalogue::State, signed_out: &[String]) -> catalogue::State {
    if seen.can_start() && signed_out.iter().any(|who| same_agent(entry, who)) {
        catalogue::State::NeedsSignIn
    } else {
        seen
    }
}

/// What a Thread that is a Manager says when it is asked to go on with another agent: its helpers were started from it and report to it.
pub(super) const MANAGER_LINE: &str = tr_const!("This Thread is a Manager and stays with its agent: its workers report to it. Open a new Thread to work with another agent");

/// What the line that says an agent is at work asks for: a turn that goes on is not cut by a choice, and the Thread's Stop is the one way to end it.
pub(super) const STOP_FIRST: &str = tr_const!("Stop the agent first, then choose another");

/// Whether the Thread is at work in the sense of a choice of another agent (`chat_is_working`): a turn that goes on, or a question of the agent's that waits for
/// its answer. The card that says the agent is not signed in is a question with nobody behind it, and the way out of it is another agent (`Continue with` on the
/// card): it does not hold the Thread at work.
pub(super) fn is_at_work(log: &chat::ChatLog) -> bool {
    chat_is_working(log) && !log.asked().is_some_and(|ask| ask.shape.sign_in)
}

/// Whether something was said in a conversation: a message of the person's or of the agent's, or something the agent did. A Thread that has only
/// its notes is empty, and a switch of the agent in it needs no brief.
pub(super) fn said_something(log: &chat::ChatLog) -> bool {
    log.items.iter().any(counts_as_said)
}

/// Whether something was said in the Thread under a new tab's page that ends the page: what `said_something` counts, less the card that asks to sign in. The page is the tab's first screen
/// and stays until a tile is chosen; the card that the start of the agent under it meets waits under the page, and is there once the tile of that agent is pressed.
pub(super) fn said_under_a_page(log: &chat::ChatLog) -> bool {
    log.items.iter().any(|item| counts_as_said(item) && !matches!(item, chat::Item::Ask(ask) if ask.shape.sign_in))
}

fn counts_as_said(item: &chat::Item) -> bool {
    matches!(item, chat::Item::User { .. } | chat::Item::Said(_) | chat::Item::Tool(_) | chat::Item::Plan(_) | chat::Item::Ask(_))
}

/// Whether an entry of the catalogue is the agent that a conversation names: by its name in any case, by its id, or as the same program (the
/// agent says `Claude` where the catalogue says `Claude Code`).
pub(super) fn same_agent(entry: &catalogue::Entry, who: &str) -> bool {
    let who = who.trim();
    if who.is_empty() {
        return false;
    }
    if entry.name.eq_ignore_ascii_case(who) || catalogue::slug(who) == entry.id {
        return true;
    }
    matches!((Product::named(&entry.name), Product::named(who)), (Some(one), Some(other)) if one == other)
}

/// Whether an agent of the catalogue is a row of the Thread's list of agents (`build162_agent_list_plain`, the owner's A610: "зачем все 22 агента еще если мы под
/// них ничего не настраивали и не тестили"). ONE rule, said here: it is installed (`State::can_start`) AND Cursio has a card for it (`vendors::by_name`: its
/// launch, its hooks, its sessions, what it can and cannot do, and, where the card was made from the real program, a real check). A program that is
/// installed and that no card knows is not a row, and neither is an agent that is not installed. The one exception is the person's own: an agent that stands in
/// their config (`[[acp_agent]]`, `Entry::own`) was added by hand, so it is a row where its program is found. The agent a Thread is with is a row whatever this
/// says (`agent_rows`).
pub(super) fn is_a_row(entry: &catalogue::Entry, state: &catalogue::State) -> bool {
    state.can_start() && (entry.own || crate::vendors::by_name(&entry.name).is_some())
}

/// The one word at the right of a row (`AgentRow::word`): said only where there is something to do or something wrong, never for an agent that is ready or only
/// found. The Automation form's chips say every state (`State::short_word`) and are not this.
fn word_of(state: &catalogue::State) -> &'static str {
    match state {
        catalogue::State::NeedsSignIn => tr!("Sign in"),
        catalogue::State::Failed(_) => tr!("Failed"),
        catalogue::State::NotFound => tr!("Not installed"),
        catalogue::State::Ready | catalogue::State::Found => "",
    }
}

/// The list of agents for a Thread that is with `who`: the agents of the catalogue that speak to a Thread and are rows (`is_a_row`: here, and with a card), in the
/// order of use (build126): the one in use, the default where it can be started, the one used last in the folder (`last`, an id), and then the ones that are ready,
/// those that wait for a sign-in and those that are only found; what is equally good keeps the order of the catalogue. The agents that are not rows are not in the
/// list at all (the last line of it, `Add an agent…`, is the way to them). The agent in use is ticked, and stays a row where it is not a row (the person
/// uninstalled it under an open Thread); one that is not in the catalogue (`who` names a program of its own) stands first, ticked.
/// `left_of` is how much of its plan an agent has told it has left, where it has, and `open_of` how many panes of the window run it now.
/// The person's table of the `+` menu with the ids of the entries that `folded` names added to what it hides, so that an agent that is another's second name is left out of the list as
/// one the person hid is (and stays a row where a Thread is with it). The person's own `order` and `hidden` stand as they were.
pub(super) fn with_folded_hidden(menu: &AgentMenu, entries: &[catalogue::Entry], folded: &dyn Fn(&catalogue::Entry) -> bool) -> AgentMenu {
    let mut menu = menu.clone();
    let extra: Vec<String> = entries.iter().filter(|entry| folded(entry) && !menu.is_hidden(&entry.id)).map(|entry| entry.id.clone()).collect();
    menu.hidden.extend(extra);
    menu
}

/// What the person said of the list (`[agent_menu]`, `config::AgentMenu`) is the plain list below: see `agent_rows_arranged`.
#[cfg(test)]
pub(super) fn agent_rows(
    entries: &[catalogue::Entry],
    named: Option<&str>,
    last: Option<&str>,
    who: &str,
    state_of: &dyn Fn(&catalogue::Entry) -> catalogue::State,
    left_of: &dyn Fn(&catalogue::Entry) -> Option<String>,
    open_of: &dyn Fn(&catalogue::Entry) -> usize,
) -> AgentList {
    agent_rows_arranged(entries, named, last, who, state_of, left_of, open_of, &AgentMenu::default())
}

/// `agent_rows` with what the person said of the list: the order of `[agent_menu] order` stands after the agent in use and the default (those two lead where they can be started)
/// and before the one used last and the state of an agent, and an agent of `hidden` is left out of the list unless a Thread is with it (it is a row, ticked, as an agent that was
/// uninstalled under an open Thread is). With nothing said it is `agent_rows` as it was: no agent is named, so every agent stands in its usual place.
#[allow(clippy::too_many_arguments)]
pub(super) fn agent_rows_arranged(
    entries: &[catalogue::Entry],
    named: Option<&str>,
    last: Option<&str>,
    who: &str,
    state_of: &dyn Fn(&catalogue::Entry) -> catalogue::State,
    left_of: &dyn Fn(&catalogue::Entry) -> Option<String>,
    open_of: &dyn Fn(&catalogue::Entry) -> usize,
    menu: &AgentMenu,
) -> AgentList {
    let mut listed: Vec<(&catalogue::Entry, catalogue::State, bool)> =
        entries.iter().filter(|entry| entry.kind == EntryKind::Acp).map(|entry| (entry, state_of(entry), catalogue::is_default(entry, named))).collect();
    let last = last.map(str::trim).filter(|id| !id.is_empty());
    // The default leads only where it can be started: one that is not installed has no place at the head of what can be chosen.
    listed.sort_by_key(|(entry, state, default)| (!same_agent(entry, who), !(*default && state.can_start()), menu.place_of(&entry.id), last.is_none_or(|id| entry.id != id), state.rank()));
    let mut in_use_found = false;
    let mut rows: Vec<AgentRow> = Vec::new();
    for (entry, state, default) in listed {
        let in_use = same_agent(entry, who);
        in_use_found |= in_use;
        if !in_use && (menu.is_hidden(&entry.id) || !is_a_row(entry, &state)) {
            continue;
        }
        // What the row's tip says under the command: that it is the default, how much of its plan it has told it has left, why its check failed.
        let mut notes: Vec<String> = Vec::new();
        if default {
            notes.push(tr!("The default").to_string());
        }
        notes.extend(left_of(entry));
        if let catalogue::State::Failed(why) = &state {
            notes.push(why.clone());
        }
        let command = if state.can_start() { catalogue::shown_line(&entry.command) } else { String::new() };
        // What it lacks is a fact of its card (`agent_list::lacks_line`): nothing is said of an agent that no card knows.
        let lacks = agent_list::lacks_line(&entry.name);
        rows.push(AgentRow { id: entry.id.clone(), name: entry.name.clone(), word: word_of(&state).to_string(), command, note: notes.join(" \u{b7} "), lacks, in_use, open: open_of(entry) });
    }
    let who = who.trim();
    if !in_use_found && !who.is_empty() {
        rows.insert(0, AgentRow { id: String::new(), name: who.to_string(), word: String::new(), command: String::new(), note: String::new(), lacks: agent_list::lacks_line(who), in_use: true, open: 0 });
    }
    let current = rows.iter().find(|row| row.in_use).map(|row| row.name.clone()).unwrap_or_default();
    AgentList { rows, current, carries: false, level: HandoffMode::Full, terminal: false, shell_lit: false, browser: false, assistant: false, split: false, opens: Default::default() }
}

impl Workspace {
    /// What the plus of the bar, the New Tab key and the menu's and the palette's New Tab do: a tab of the kind that `new_tab` says. Where it says Thread the tab is the
    /// PAGE of tiles (`start_tab`, `design32_new_tab_start_page`): nothing is chosen on it yet, and the tab becomes the agent's Thread or a Terminal when it is.
    pub(super) fn open_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.board_gives_way(window, cx);
        self.board_gives_way(window, cx);
        match self.config.new_tab() {
            NewTabOpens::Thread => self.new_page_tab(window, cx),
            NewTabOpens::Terminal => self.new_terminal_tab(window, cx),
        }
    }

    /// A tab with a plain shell, in the folder of the pane in front: New Terminal, and what New Tab is where `new_tab` says `terminal`.
    pub(super) fn new_terminal_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cwd = self.current_directory(cx);
        // The one door that asks for the program of `terminal_command` (`terminal_program.rs`): the login shell where there is none.
        let program = self.terminal_program(cwd.as_deref(), cx);
        self.open_tab_with_program(cwd, None, program, window, cx);
    }

    /// The first tab of a window that has no tab to restore (a new home, or saved tabs that are all gone), and the tab that a window puts back when
    /// its last tab is closed and it stays up (`open_fresh_tab`, b694), and of nothing else. Where a new tab
    /// is a Thread (`new_tab`, which a person's window has unless the config says `terminal`) it is the PAGE of tiles that the plus makes (`open_page_tab_in`), with the
    /// agent that a new Thread takes (`agent_for_new_thread`) lit: the window opens on the choice, not on a shell that has to be left first. With no
    /// agent that can be started the tab is a Thread that has none, says so and has the list of agents open on the lines that install them; nothing is run
    /// for the person, as for the plus. It is a plain shell where `new_tab = "terminal"` says so and in the window of another computer (what a
    /// Thread there is made of is not known from here). A window that restores tabs does not come here, and Open Folder (`open_folder_chosen`)
    /// is its own way.
    pub(super) fn open_first_tab(&mut self, dir: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_none() && self.config.new_tab() == NewTabOpens::Thread {
            self.open_page_tab_in(dir, window, cx);
        } else {
            // The shell of `new_tab = "terminal"` is a new Terminal too: it runs the program of `terminal_command` (none on another computer).
            let program = self.terminal_program(dir.as_deref(), cx);
            self.open_tab_with_program(dir, None, program, window, cx);
        }
    }

    /// A new tab that is the page of tiles, in the folder of the pane in front. Where no agent can be started it is the Thread that has none, which says so.
    pub(super) fn new_page_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cwd = self.current_directory(cx);
        self.beginning_a_thread(|this| this.open_page_tab_in(cwd, window, cx));
    }

    /// What a folder is kept under in the memory of the last agent (`LastAgents`): the root of the project it is in, and the folder itself where it
    /// is in no project, so that a choice made there is kept as well. A person's own folder is often none (the home folder is never a project, and
    /// a folder that was only `cd`-ed into is not made one), and before this a Thread started or switched there was noted nowhere: the next window
    /// did not meet the agent that was chosen, and the first of the list won every time. None on another computer (its folders are not looked into
    /// from here) and for a Thread that has no folder.
    pub(super) fn memory_key_of(&self, dir: Option<&Path>) -> Option<PathBuf> {
        let dir = dir.filter(|dir| self.machine.is_none() && !dir.as_os_str().is_empty())?;
        let home = crate::procinfo::home();
        match self.find_project(dir, home.as_deref()) {
            Some(found) => Some(found.root),
            // The folder made for a Thread that has no project (`scratch_threads`) is a new one each time: what is kept of the agent is kept for the home folder, where those Threads start.
            None if home.is_some() && crate::thread_scratch::folder_of(&crate::thread_scratch::root(), dir).is_some() => home,
            None => Some(dir.to_path_buf()),
        }
    }

    /// Opens a tab that is a Thread from its first frame, in the folder of the pane in front. `agentless_ok` is whether a Thread with no
    /// agent may open where none is found (the plus and the New Tab key: the person asked for a Thread and has to be told why it has none);
    /// without it nothing opens and the window says so in a line (New Thread, and a Thread that a quick entry starts for words that are
    /// to be said in it). The pane that was opened is the answer.
    pub(super) fn open_thread_tab(&mut self, agentless_ok: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let cwd = self.current_directory(cx);
        self.open_thread_tab_in(cwd, agentless_ok, window, cx)
    }

    /// The agent that a New Thread started in `cwd` takes: that of the profile the settings name for a new Thread (`default_profile_start`), else (`agent_for_new_thread`) the one
    /// used last in its project, else the one used last anywhere, else the one the settings name, else the first that is ready. It is the one place for the choice, asked by the
    /// press (`open_thread_tab_in`) and by the adapter that is held before the press (`warm_watch::first_new_thread`), so that the adapter that waits is the agent that the press
    /// starts. None where no agent can be started. An agent stands as the window's own place has it (`standing_in_window`): the window of a Computer starts what that Computer has.
    pub(super) fn agent_for_a_new_thread_in(&self, cwd: Option<&Path>, cx: &gpui_kit::App) -> Option<catalogue::Entry> {
        // The profile that the settings name for a new Thread comes first, with the very agent that a press on it starts, so the adapter that waits is that one too.
        if let Ok(Some((entry, _))) = self.default_profile_start() {
            return Some(entry);
        }
        let root = self.memory_key_of(cwd);
        let merged = catalogue::merged(&self.config);
        // An agent that asked to sign in in a Thread here, and has said nothing since, is not the one for the next (`as_asked`).
        let signed_out = self.signed_out_here(&merged.entries, cx);
        let state_of = |entry: &catalogue::Entry| as_asked(entry, self.standing_in_window(entry), &signed_out);
        let last = root.as_deref().and_then(|root| self.projects.agents.of(root));
        // The agent that the settings name is the one of the folder the Thread starts in: a project may say its own.
        let named = self.settings_in(cwd).default_chat_agent;
        agent_for_new_thread(&merged.entries, named.as_deref(), last, self.projects.agents.latest(), &state_of).cloned()
    }

    /// The name of the agent that a New Thread started from here takes, for the lines that say what a press starts (`agent_for_a_new_thread_in`, in the folder of the pane in front).
    pub(super) fn new_thread_agent(&self, cx: &gpui_kit::App) -> Option<String> {
        self.agent_for_a_new_thread_in(self.current_directory(cx).as_deref(), cx).map(|entry| entry.name)
    }

    /// The same in the folder that is given (the menu bar's New Tab has the start folder, as its shell has).
    pub(super) fn open_thread_tab_in(&mut self, cwd: Option<PathBuf>, agentless_ok: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        // The profile that the settings name for a new Thread starts with its model, effort and mode on the line. One that cannot be started from here is told in the pane
        // of the Thread that opens, and the agent that a new Thread would take starts as it did.
        let unstartable = match self.default_profile_start() {
            Ok(Some((entry, line))) => return self.start_thread_tab(cwd, &entry, line, window, cx),
            Ok(None) => None,
            Err(why) => Some(why),
        };
        let chosen = self.agent_for_a_new_thread_in(cwd.as_deref(), cx);
        let Some(entry) = chosen else {
            if !agentless_ok {
                let on = self.machine.as_deref().map_or(Host::ThisMac, Host::Computer);
                self.say_here(no_agent_found_line(AgentKind::Thread, on), true, cx);
                return None;
            }
            return Some(self.open_agentless_thread(cwd, window, cx));
        };
        let line = entry.start_line_with_starts(&self.config);
        let pane = self.start_thread_tab(cwd, &entry, line, window, cx);
        if let Some(why) = unstartable {
            self.say_here(why, true, cx);
        }
        pane
    }

    /// What the profile that the settings name as the one New Thread starts (`default_profile`) would start: the agent and the whole line, the very ones that a press on that
    /// profile in the menu of the plus starts (`profile_start`). None where the settings name none, where no profile has the name (the row says it is the agent used last
    /// then), and in the window of another computer, where what a Thread is made of is not known from here: the choice of the agent stands as it was. An error, in the words
    /// of a line of the window, where the profile is there and cannot be started from here (its agent is not installed, or it names none that Cursio knows).
    pub(super) fn default_profile_start(&self) -> Result<Option<(catalogue::Entry, String)>, String> {
        let Some(named) = self.config.default_profile.as_deref().map(str::trim).filter(|named| !named.is_empty()) else {
            return Ok(None);
        };
        if self.machine.is_some() {
            return Ok(None);
        }
        let Some(profile) = crate::config::ProfileConfig::find(&self.config.profiles, named) else {
            return Ok(None);
        };
        self.profile_start(&profile.name).map(Some).map_err(|why| format!("{}: {why}", profile.name))
    }

    /// A tab that is a Thread of `entry`, started by `line` (the entry's own start line, or that line with a profile's model, effort and mode on it).
    pub(super) fn start_thread_tab(
        &mut self,
        cwd: Option<PathBuf>,
        entry: &catalogue::Entry,
        line: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        self.start_thread_in(None, cwd, entry, line, window, cx)
    }

    /// The same in the new pane of a split of `axis` (`start_tab::split_as_page`): the Thread is up beside the pane that was split.
    pub(super) fn start_thread_split(
        &mut self,
        axis: Axis,
        cwd: Option<PathBuf>,
        entry: &catalogue::Entry,
        line: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        self.start_thread_in(Some(axis), cwd, entry, line, window, cx)
    }

    /// A Thread of `entry` in a tab of its own, or, with an axis, in the new pane of a split of the pane in front.
    fn start_thread_in(
        &mut self,
        split: Option<Axis>,
        cwd: Option<PathBuf>,
        entry: &catalogue::Entry,
        line: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let root = self.memory_key_of(cwd.as_deref());
        // A Thread that starts where no project is gets a folder of its own (`scratch_threads`); the one that a split starts works where the pane it is split from does.
        let cwd = if split.is_none() { self.thread_folder(cwd) } else { cwd };
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        let pane = match split {
            None => {
                self.open_tab(cwd, Some(format!("{line}\r")), window, cx);
                self.tabs.get(self.active).map(|tab| tab.focused)?
            }
            // A pane that has no room for two is not split and says so (`split_into_program`): the one that has the keyboard is the pane that was there, and no Thread is seeded in it.
            Some(axis) => self.split_into(axis, cwd, Some(format!("{line}\r")), window, cx)?,
        };
        // The conversation is there before the first frame: the pane shows a Thread that is starting its agent (the row over the field, the
        // line of the start), and not the shell that the line is typed into. Where the Thread is an assistant's, the pane is told whose work it is first: the Thread that is made over it reads its
        // saved words as it is made, and the number of a pane is no name for one assistant's words (`Terminal::draft_scope`).
        let scope = self.assistants.scope_next.take();
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| {
                terminal.set_draft_scope(scope);
                terminal.seed_chat_meta(entry.name.clone(), folder, cx);
            });
        }
        self.chat_changed(pane, window, cx);
        self.ask_the_last_level(pane, &entry.name, &line, window, cx);
        if let Some(root) = root
            && self.projects.agents.note(&root, &entry.id)
        {
            self.touch(cx);
        }
        Some(pane)
    }

    /// A tab that is a Thread with no agent in it: its room says that none was found (`ChatLog::agentless`).
    fn open_agentless_thread(&mut self, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let pane = self.open_agentless_tab(cwd, window, cx);
        // The list of agents is open at once, on the lines that install them: the Thread has none, and that is what it is for.
        let at = self.head_door_at(pane);
        self.open_agents_door(pane, at, window, cx);
        pane
    }

    /// The tab of `open_agentless_thread` with its list of agents still shut: a Thread with no agent in it, in `cwd`. What is put in it before an agent is chosen (the rows of a
    /// Thread that was imported from a file) stays above whatever the agent that is chosen goes on with.
    pub(super) fn open_agentless_tab(&mut self, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        self.open_tab(cwd, None, window, cx);
        let pane = self.tabs.get(self.active).map(|tab| tab.focused).unwrap_or_default();
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.seed_agentless(folder, cx));
        }
        self.chat_changed(pane, window, cx);
        pane
    }

    /// Whether the pane holds a Thread whose agent can be changed from here: a conversation on this computer (the agents of another computer are not
    /// looked into from here), and not omp's own screen.
    pub(super) fn is_switchable_thread(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.machine.is_none()
            && self.panes.get(&id).is_some_and(|pane| {
                let terminal = pane.terminal.read(cx);
                !terminal.tsp && terminal.chat().is_some()
            })
    }

    /// The list of agents of the Thread in a pane (`agent_rows`), with what goes along where something was said in it. None where the Thread is not
    /// to be switched from here (`is_switchable_thread`). A Manager has the list too: its choice is answered with a line.
    pub(super) fn agent_list_for(&self, id: PaneId, cx: &gpui_kit::App) -> Option<AgentList> {
        if !self.is_switchable_thread(id, cx) {
            return None;
        }
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let log = terminal.chat()?;
        let merged = catalogue::merged(&self.config);
        let state_of = |entry: &catalogue::Entry| catalogue::standing_kept(entry, &self.found);
        let left_of = |entry: &catalogue::Entry| crate::limits::said_for(&entry.name).as_ref().and_then(crate::limits::left_words);
        let named = self.settings_of_pane(id, cx).default_chat_agent;
        // The agent that was used last in the folder of the Thread, which a new Thread there takes (`agent_for_new_thread`).
        let cwd = terminal.cwd.clone().or_else(|| log.folder());
        let last = self.memory_key_of(cwd.as_deref()).and_then(|root| self.projects.agents.of(&root).map(str::to_string));
        // The panes of this window that run an agent now, by the names they tell (`agents`: a Thread's agent, a program's own name).
        let here = self.agents(cx);
        let open_of = |entry: &catalogue::Entry| here.iter().filter(|agent| agent.outside.is_none() && agent.gone.is_none() && same_agent(entry, &agent.name)).count();
        let menu = self.agent_menu_here(&merged.entries);
        let mut list = agent_rows_arranged(&merged.entries, named.as_deref(), last.as_deref(), &log.who, &state_of, &left_of, &open_of, &menu);
        list.carries = said_something(log);
        list.level = self.handoff_choice(id, cx).0;
        // A Thread that has said nothing can be a shell: the row `Terminal` heads its list (`pick_terminal`).
        list.terminal = !list.carries;
        Some(list)
    }

    /// The tiles of the new tab's page for the Thread in a pane (`chat_ui::start_page`, `design32_new_tab_start_page`): the agents that are here, as `agent_list_for` has them,
    /// but in an order that STAYS when one is chosen (the default where it can be started, then the ones that are ready, those that wait for a sign-in and those that are
    /// only found; what is equally good keeps the order of the catalogue), so that a tile is never under the pointer one moment and gone from it the next. The Thread's own
    /// agent is the one marked, and `Browser` and then `Terminal`, the two that are no agent's, follow them; `New assistant…` is the last, on this Mac and not on the page of a new pane. None where the Thread is not to be switched from here (`is_switchable_thread`), where it is a Manager's (its
    /// choice is only ever answered with a line) and where something was said in it (`said_under_a_page`): the page is the tab's first screen, and the head's list is the way after it. A sign-in card
    /// that the Thread under the page meets is nothing said: the page stays over it until a tile is chosen.
    pub(super) fn start_list_for(&self, id: PaneId, cx: &gpui_kit::App) -> Option<AgentList> {
        if !self.is_switchable_thread(id, cx) || self.session.is_manager(id) {
            return None;
        }
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let log = terminal.chat()?;
        if said_under_a_page(log) {
            return None;
        }
        let named = self.settings_of_pane(id, cx).default_chat_agent;
        // A cold page (`Pane::cold_page`) lights the agent that a new tab takes there, as the page of the window with no tab does; it holds no Thread of that agent.
        let cold = self.panes.get(&id).is_some_and(|held| held.cold_page);
        let cwd = terminal.cwd.clone().or_else(|| log.folder());
        let last = if cold { self.memory_key_of(cwd.as_deref()).and_then(|root| self.projects.agents.of(&root).map(str::to_string)) } else { None };
        // A Thread that has no agent is the host of the page of a split of a Terminal: its Terminal is the lit tile, and no agent is.
        let parent = self.panes.get(&id)?.bot_split.as_ref().and_then(|(_, tie)| crate::vendors::by_key(&tie.agent));
        let lit = match (cold, log.agentless, parent) {
            (true, _, Some(agent)) => Lit::Thread(agent.spec().display_name),
            (true, _, None) => Lit::NewTab { last: last.as_deref() },
            (false, true, _) => Lit::Shell,
            (false, false, _) => Lit::Thread(&log.who),
        };
        let mut list = self.start_rows(named.as_deref(), lit);
        list.split = self.is_split_pane(id);
        // What is chosen on the page of a new pane fills that pane, and an assistant's Thread opens in a tab of its own: that page has no tile that makes an assistant.
        list.assistant &= !list.split;
        Some(list)
    }

    /// The tiles of the page of the window that has no tab, which is no Thread yet: the same list, with the agent that a new tab in the start folder would take lit
    /// (`agent_for_new_thread`, the rule that `open_first_tab` follows).
    pub(super) fn start_list_for_new_tab(&self, dir: Option<&Path>) -> AgentList {
        let named = self.settings_in(dir).default_chat_agent;
        let root = self.memory_key_of(dir);
        let last = root.as_deref().and_then(|root| self.projects.agents.of(root));
        self.start_rows(named.as_deref(), Lit::NewTab { last })
    }

    /// The agents that have a tab in the first menu, each as the key of its card, its name and the line that starts it: the ready agents of the window's list, in its order (the page's rows,
    /// `start_rows`, kept for a second). What the window reads the models of by itself (`model_reads.rs`).
    pub(super) fn agents_to_read(&self) -> Vec<(&'static str, String, String)> {
        let list = self.start_rows(None, Lit::Shell);
        list.rows
            .iter()
            .filter(|row| row.word.is_empty() && !row.command.is_empty())
            .filter_map(|row| crate::vendors::by_name(&row.name).map(|vendor| (vendor.spec().key, row.name.clone(), row.command.clone())))
            .collect()
    }

    /// The agents of the window's list (`start_rows`: switched on in the menu of `+`, here and with a card of Cursio's), each with whether the window knows that it asks to sign in (its state says it waits for a sign-in, or
    /// it said so itself: `signed_out_names`; `on_by_state`). What the foot of the tab list (`list_limits.rs`) and the window's own asking of the plans (`limits::at_hand`) need to know of who is on; the look is the
    /// list's own, kept for a second. A build for a test has no agent on until the test says so (`on_in_test`): what is installed on the computer that runs it must not change what a test draws.
    pub(super) fn agents_on(&self) -> Vec<(String, bool)> {
        #[cfg(test)]
        return ON_IN_TEST.with(|on| on.borrow().clone());
        #[cfg(not(test))]
        {
            let list = self.start_rows(None, Lit::Shell);
            let kept = self.start_kept.borrow();
            let signed_out = self.signed_out_names(&kept.merged.entries);
            on_by_state(&list.rows, &|row| kept.state_of(&row.id, &row.name), &signed_out)
        }
    }

    /// The person's table of the `+` menu with the agents that are folded into another (`catalogue::is_folded`: Cursor Agent where its program is Grok's too) hidden as well, so that one program is listed
    /// once. Hidden here means what it means for the person's own table: left out of the list except where a Thread is with it now. Only in the window of this Mac, whose files are the ones that were looked at.
    fn agent_menu_here(&self, entries: &[catalogue::Entry]) -> AgentMenu {
        if self.machine.is_some() {
            return self.config.agent_menu.clone();
        }
        with_folded_hidden(&self.config.agent_menu, entries, &catalogue::is_folded)
    }

    /// The rows of the page's tiles, with `lit` marked. The look at the agents is made once a second (`StartKept`): the page is drawn at every frame.
    fn start_rows(&self, named: Option<&str>, lit: Lit) -> AgentList {
        let mut kept = self.start_kept.borrow_mut();
        if kept.at.is_none_or(|at| at.elapsed() >= START_KEEPS) {
            let merged = catalogue::merged(&self.config);
            let states = merged.entries.iter().map(|entry| catalogue::standing_kept(entry, &self.found)).collect();
            *kept = StartKept { at: Some(Instant::now()), merged, states, screens: self.screen_lines() };
        }
        let kept = &*kept;
        let state_of = |entry: &catalogue::Entry| kept.state_of(&entry.id, &entry.name);
        let left_of = |entry: &catalogue::Entry| crate::limits::said_for(&entry.name).as_ref().and_then(crate::limits::left_words);
        // No agent is in use and none was used last for the order of the list: it is the order of the page and does not move with a press.
        let menu = self.agent_menu_here(&kept.merged.entries);
        let mut list = agent_rows_arranged(&kept.merged.entries, named, None, "", &state_of, &left_of, &|_| 0, &menu);
        let chosen = match lit {
            Lit::Thread(_) | Lit::Shell => None,
            // The page lights the agent that a new tab takes: one that asked to sign in here and has said nothing since stands aside for the page as it does for the tab (`as_asked`).
            Lit::NewTab { last } => {
                let signed_out = self.signed_out_names(&kept.merged.entries);
                let asked = |entry: &catalogue::Entry| as_asked(entry, state_of(entry), &signed_out);
                agent_for_new_thread(&kept.merged.entries, named, last, self.projects.agents.latest(), &asked).map(|entry| entry.id.clone())
            }
        };
        for row in &mut list.rows {
            row.in_use = match lit {
                Lit::Thread(who) => kept.merged.entries.iter().find(|entry| entry.id == row.id).is_some_and(|entry| same_agent(entry, who)),
                Lit::NewTab { .. } => chosen.as_deref() == Some(row.id.as_str()),
                Lit::Shell => false,
            };
        }
        list.current = list.rows.iter().find(|row| row.in_use).map(|row| row.name.clone()).unwrap_or_default();
        list.terminal = true;
        list.shell_lit = matches!(lit, Lit::Shell);
        // The Browser is the other tile that is no agent's, and stands before the Terminal.
        list.browser = true;
        // The tile that makes an assistant is the last: assistants are this Mac's, as the palette's `New assistant` and the line of the menu of the plus are (`Command::NewAssistant`).
        list.assistant = self.machine.is_none();
        // How a tile opens its agent: in the form its person chose, with the other form offered where the agent has a screen to start here (`opens_in`).
        for row in &list.rows {
            let screen = kept.screens.iter().any(|(name, _)| agents::same_agent(name, &row.name));
            let terminal = screen && agents::opens_in(&self.config, &row.name) == agents::Form::Terminal;
            if screen {
                list.opens.insert(row.id.clone(), agent_list::Opens { terminal, other: true });
            }
        }
        list
    }

    /// What the Thread in `id` can go on with when its own agent cannot (`chat_states::continue_with::ready_list`): every agent that is here, not said to be
    /// signed out and with room in the plan it told of, the one used last first. The limit line offers the first of them and keeps its retry where there is none;
    /// the card that asks to sign in offers the first and, behind a chevron, the rest, and says so where there is none. None where the Thread is not to be
    /// switched from here (another computer, a Manager, omp's own screen). What the choice then does is the list's own (`pick_agent`), which refuses a Thread
    /// that is at work and goes on in the same pane.
    pub(super) fn continue_choice_for(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Next> {
        if !self.is_switchable_thread(id, cx) || self.session.is_manager(id) {
            return None;
        }
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let who = terminal.chat()?.who.clone();
        // The limit lifts while its line is shown: the agent that stopped tells, freshly, that it has room. The offer of the limit line goes and the retry is the
        // way on (`Next::lifted`); the card that asks to sign in has no limit and does not read it. It is the plan of the account that the next turn runs on that is read, and not that of the
        // account the Thread was begun on: a turn runs on the account that the Thread's folder works on, the one in use or the project's own (`Engine::account_moved`), in a new session where the
        // Thread was begun on another. The feed holds the account in use's reading and no other's, so where the folder works on another account the plan is not known and the limit has not lifted.
        let next = limit_go_on::account_of(&who, terminal.cwd.as_deref()).map(|dir| crate::vendors::session_actions::Said::account_name(&dir));
        let lifted = crate::limits::said_on(&who, next.as_deref()).is_some_and(|said| continue_with::has_room(&said));
        let merged = catalogue::merged(&self.config);
        let vendor_of = |entry: &catalogue::Entry| crate::vendors::by_name(&entry.name);
        // One candidate for each agent of the catalogue that speaks to a Thread and is one of the cards, but for the one the Thread is with.
        let candidates: Vec<(Candidate, &catalogue::Entry)> = merged
            .entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::Acp && !same_agent(entry, &who) && !catalogue::is_folded(entry))
            .filter_map(|entry| {
                let agent = vendor_of(entry)?;
                let (installed, signed_in) = continue_with::standing_of(&catalogue::standing_kept(entry, &self.found));
                Some((Candidate { agent, installed, signed_in, full: continue_with::is_full(crate::limits::said_for(&entry.name).as_ref()) }, entry))
            })
            .collect();
        let facts: Vec<Candidate> = candidates.iter().map(|(candidate, _)| *candidate).collect();
        // The agents in the order they were used in, the latest first, as the memory of the projects keeps them.
        let last_used: Vec<crate::vendors::VendorId> =
            self.projects.agents.saved().iter().filter_map(|(_, agent)| merged.entries.iter().find(|entry| entry.id == *agent).and_then(vendor_of)).collect();
        let ready = continue_with::ready_list(crate::vendors::by_name(&who), &facts, &last_used)
            .into_iter()
            .filter_map(|vendor| {
                let (_, entry) = candidates.iter().find(|(candidate, _)| candidate.agent == vendor && candidate.ready())?;
                Some(Ready { vendor, id: entry.id.clone(), name: entry.name.clone() })
            })
            .collect();
        Some(Next { ready, lifted })
    }

    /// The list of agents as a popover, to stand in the slot of the pane's menu (`Door::Agents`): a row is a choice (`pick_agent`, which puts the
    /// popover away first). What a choice carries is said in the one line at the foot of the list (`agent_list::foot_words`); the level is the door's and
    /// Settings' (`switch_default`).
    pub(super) fn agents_popup(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<PopupMenu>> {
        let list = self.agent_list_for(id, cx)?;
        let chat = self.panes.get(&id).and_then(|pane| pane.chat.clone());
        // The changes a level carries are read before the list is shown, so that they are there when an agent is chosen.
        let default = self.switch_default();
        if let Some(chat) = &chat {
            chat.update(cx, |chat, cx| chat.prepare_handoff_with(default, cx));
        }
        let this = cx.entity().downgrade();
        let pick: PickAgent = Rc::new(move |agent: &str, alt: bool, window: &mut Window, cx: &mut gpui_kit::App| {
            let agent = agent.to_string();
            let look = agent_list::looks_first(&agent, alt, window);
            this.update(cx, |this, cx| {
                this.close_pane_menu(window, cx);
                if look {
                    this.handoff_preview_ask(id, Switch::asked(&agent), crate::chat_ui::handoff_preview::PreviewAsk::Open, window, cx);
                } else {
                    this.pick_agent(id, &agent, alt, window, cx);
                }
            })
            .ok();
        });
        let theme = self.theme;
        Some(crate::controls::build_menu(window, cx, None, move |menu, _, _| agent_list::fill_menu(menu, &list, pick, theme)))
    }

    /// Notes that `agent` is the one used last in the project of `dir` (or in `dir` itself where it is in none, `memory_key_of`): a new Thread there
    /// takes it, and so does a Thread in a folder with no memory of its own, in this window or the next (`LastAgents::latest`).
    pub(super) fn note_agent_used(&mut self, dir: Option<&Path>, agent: &str, cx: &mut Context<Self>) {
        if let Some(root) = self.memory_key_of(dir)
            && self.projects.agents.note(&root, agent)
        {
            self.touch(cx);
        }
    }

    /// Says, in the pane, why a choice of agent or a hand-off did not go on: in the window's column of notices, which a Thread's field raises so that the card stands over it (it is about what the
    /// field's row of buttons can do, and the card clears the lower edge of the mic and Stop; `PaneNote::above_field`), at the foot of the window for any other pane. The line is a
    /// sentence of a dozen words and not a quick note (`NOTED`, a second, which is for "Copied"): it stays as long as any trouble of the window does
    /// (`say_here`), or as long as a settled note when it is not a trouble, so that it can be read before it goes.
    pub(super) fn say_why(&mut self, pane: PaneId, text: String, bad: bool, cx: &mut Context<Self>) {
        self.say_note(pane, text, bad, if bad { TROUBLED } else { SETTLED }, true, cx);
    }

    /// A row of the list of agents was chosen for the Thread in `pane`. Where the agent is not here (a list that was out of date: the list has only the agents
    /// that are here), its install line is copied and said (nothing is run). A Manager and a Thread at work are refused in a plain line. A Thread that has said nothing goes on with the agent at once, in the same
    /// pane; one that has said something goes on with it in the same pane too, with a brief of what was said (`continue_in_place`), or in a new tab
    /// as a hand-off always did where `alt` says so.
    pub(super) fn pick_agent(&mut self, pane: PaneId, agent: &str, alt: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_agent_with(pane, agent, None, false, alt, window, cx);
    }

    /// A tile of the new tab's page was chosen for the pane: `pick_agent`, but the form the agent opens in is the person's (`agents::opens_in`) or the one the door names (`form`: the
    /// tile's second action says it). In the Terminal the pane becomes the agent's own screen, in the same place and folder (`replace_with_program`), and the agent is noted as the one
    /// used last there; it needs no Thread under it, and none is made. A Manager, an agent that cannot be started here and an agent with no screen to start here go the way of a Thread, which is
    /// where their refusals are said.
    pub(super) fn pick_agent_as(&mut self, pane: PaneId, agent: &str, form: Option<Form>, alt: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((entry, line, cwd)) = self.screen_start_for(pane, agent, form, cx) {
            // A folder that is gone is said, and nothing else is done: the page stays for another choice.
            if !self.folder_is_there(cwd.as_deref(), cx) {
                return;
            }
            self.note_agent_used(cwd.as_deref(), &entry.id, cx);
            self.replace_with_program(pane, cwd, Some(format!("{line}\r")), window, cx);
            return;
        }
        if !alt && !matches!(agent, agent_list::ADD_AGENT | agent_list::TERMINAL | agent_list::BROWSER)
            && self.panes.get(&pane).is_some_and(|p| p.page && p.bot_split.is_some())
        {
            return self.pick_split_bot(pane, agent, window, cx);
        }
        self.pick_agent_with(pane, agent, None, false, alt, window, cx);
    }

    /// What a pane that is a page opens as its agent's own screen, for the tile `agent`: the entry, the line that starts the screen and the folder. None where the tile is no agent's,
    /// the pane is a Manager's or holds something that was said, the agent cannot be started here, the form is the Thread's, or there is no screen to start (`screen_line_for`).
    fn screen_start_for(&self, pane: PaneId, agent: &str, form: Option<Form>, cx: &gpui_kit::App) -> Option<(catalogue::Entry, String, Option<PathBuf>)> {
        if matches!(agent, agent_list::ADD_AGENT | agent_list::TERMINAL | agent_list::BROWSER) || self.session.is_manager(pane) {
            return None;
        }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let log = terminal.chat()?;
        if said_something(log) || is_at_work(log) {
            return None;
        }
        let cwd = terminal.cwd.clone().or_else(|| log.folder());
        let merged = catalogue::merged(&self.config);
        let entry = merged.entries.iter().find(|entry| entry.id == agent && entry.kind == EntryKind::Acp)?.clone();
        if !catalogue::standing(&entry, &agents::search_dirs_within(), &self.found).can_start() {
            return None;
        }
        let line = self.screen_line_for(&entry.name, form)?;
        Some((entry, line, cwd))
    }

    /// `pick_agent` for a row of the first menu's tab of another agent (`chat_ui::agent_tabs`, `from_tabs`): `model` is the value the row gave, which goes along only where the
    /// agent's card names a flag that starts it with a model and the window saw the agent list that value (`agent_tabs::carries`); otherwise the agent is started at
    /// its own default and the first menu of the new Thread opens by itself, once, when its chip is drawn (`ChatView::want_model_menu`; not where the person has begun to write by then).
    /// A hand-off to a new tab (`alt`, where the pane has a session to carry) starts from that session and carries no model; where `alt` cannot be done the
    /// switch is in place and the model goes along as it does for a press with no key.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pick_agent_with(&mut self, pane: PaneId, agent: &str, model: Option<&str>, from_tabs: bool, alt: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_agent_then(pane, agent, model, from_tabs, alt, Then::Switch, window, cx);
    }

    /// `pick_agent_with`, with what it does at the end told: it switches, or only shows on the card over the field what the switch would send (`Then::Show`, from `handoff_preview.rs`). Every
    /// refusal before that is the same for both, so a card is never shown for a switch that would not be made.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pick_agent_then(&mut self, pane: PaneId, agent: &str, model: Option<&str>, from_tabs: bool, alt: bool, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        // The last line of the list is no agent: the Agents page of Settings, where the whole catalogue is (nothing is installed or run, and the Thread is as it was).
        if agent == agent_list::ADD_AGENT {
            cx.emit(WorkspaceEvent::AgentCatalogue);
            return;
        }
        let Some((who, working, said, cwd)) = self.panes.get(&pane).and_then(|held| {
            let terminal = held.terminal.read(cx);
            let log = terminal.chat()?;
            let cwd = terminal.cwd.clone().or_else(|| log.folder());
            Some((log.who.clone(), is_at_work(log), said_something(log), cwd))
        }) else {
            return;
        };
        if agent == agent_list::TERMINAL {
            self.pick_terminal(pane, &who, working, said, cwd, window, cx);
            return;
        }
        if agent == agent_list::BROWSER {
            self.pick_browser(pane, &who, working, said, cwd, window, cx);
            return;
        }
        let merged = catalogue::merged(&self.config);
        let Some(entry) = merged.entries.iter().find(|entry| entry.id == agent && entry.kind == EntryKind::Acp).cloned() else { return };
        if same_agent(&entry, &who) {
            return;
        }
        let dirs = agents::search_dirs_within();
        if !catalogue::standing(&entry, &dirs, &self.found).can_start() {
            let line = entry.how_to_install.first().map(|hint| hint.command.clone());
            if let Some(line) = &line {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(line.clone()));
            }
            self.say_why(pane, agent_missing_words(&entry.name, line.as_deref()), line.is_none(), cx);
            return;
        }
        if self.session.is_manager(pane) {
            self.say_why(pane, tr!(MANAGER_LINE).to_string(), true, cx);
            return;
        }
        if working {
            let at_work = if who.trim().is_empty() { tr!("This agent").to_string() } else { who.trim().to_string() };
            self.say_why(pane, tr_f!("{at_work} is at work. {STOP_FIRST}", at_work = at_work, STOP_FIRST = tr!(STOP_FIRST)), true, cx);
            return;
        }
        // The alt key asks for a new tab, as the hand-off door always did: where that cannot be done (an agent that has no session of its own read here)
        // the work goes on in this pane, and then the model of the row goes along as it does for a press with no key.
        let hand_off = if alt && said { Product::named(&entry.name).filter(|_| self.source_of_pane(pane, cx).is_some()) } else { None };
        let carried = if hand_off.is_some() { None } else { model.filter(|model| model_goes_along(&entry, model)) };
        let line = match carried {
            Some(model) => entry.start_line_with_model(model),
            None => entry.start_line(),
        };
        // A row of the tabs that carried no model leaves the choice of it to the person, in the first menu of the new Thread.
        let wish = from_tabs && carried.is_none() && hand_off.is_none();
        if !said {
            self.with_switch_skills(pane, entry, line, cwd, window, cx, move |ws, entry, line, cwd, window, cx| {
                let new_pane = ws.replace_for_agent_switch(pane, &line, cwd, &entry, &[], String::new(), None, None, window, cx);
                ws.switched_into(new_pane, &entry, &line, (wish, false), window, cx);
            });
            return;
        }
        if let Some(to) = hand_off {
            self.hand_off_pane(pane, to, window, cx);
            return;
        }
        // The old agent's programs end with its pane: where it left some running the Thread asks first, in a card over its field (`chat_ui/leaving.rs`, b2080), and the
        // switch waits for a press on `Switch anyway`, which comes back through here and goes by. A new tab (`hand_off`, above) leaves the old Thread alive and is not asked, and a card that
        // only shows what would be sent asks nothing: it ends no program.
        if then == Then::Switch
            && let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone())
            && chat.update(cx, |chat, cx| chat.ask_before_leaving(&entry.name, agent, model, from_tabs, cx))
        {
            return;
        }
        let switch = Switch { to: entry.name.clone(), id: entry.id.clone(), model: model.map(str::to_string), from_tabs };
        self.continue_in_place(pane, entry, line, cwd, wish, (then, switch), window, cx);
    }

    /// The level of effort that the person picked last for the agent `agent` is where its new Thread in `pane` starts: asked once the agent is up, and only where the Thread's own
    /// model offers it (`carry_options_into`, as for the options that a switch of agent carries over). A start that names its own effort (`line`) asks for nothing here. Every door that
    /// begins a Thread of an agent asks it, the switch of a Thread to another agent among them.
    pub(super) fn ask_the_last_level(&mut self, pane: PaneId, agent: &str, line: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(card) = crate::vendors::by_name(agent)
            && let Some(level) = crate::small_jobs::asked_of_a_new_thread(card.spec().key, line)
        {
            self.carry_options_into(pane, vec![level], window, cx);
        }
    }

    /// The Thread that a switch of agent began in `pane`: the level picked last for its agent is asked (`ask_the_last_level`), and the first menu opens where the row that was pressed
    /// carried no model (`wish`). A switch that goes back to a session of the agent's own (`resumes`) goes on at the level that session was left at.
    fn switched_into(&mut self, pane: Option<PaneId>, entry: &catalogue::Entry, line: &str, (wish, resumes): (bool, bool), window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = pane else { return };
        if !resumes {
            self.ask_the_last_level(pane, &entry.name, line, window, cx);
        }
        if wish {
            self.want_model_menu(pane, cx);
        }
    }

    /// The first menu of the model of the Thread in `pane` is to open by itself when its chip is drawn (`ChatView::want_model_menu`).
    fn want_model_menu(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.read(cx).want_model_menu();
        }
    }

    /// The row `Terminal` of the list was chosen for the Thread in `pane`: this tab becomes a plain shell, in the same pane and the same folder
    /// (`replace_with_shell`), and the Thread that was there goes, with what is written in its field kept as a draft (`replace_pane` does that too). Only a
    /// Thread that has said nothing has the row; the refusals are those of a choice of an agent, in the same words: a Manager stays what it is, and an
    /// agent that is at work is not cut. A Thread that has said something and is at rest is left as it is, quietly: the list that had the row was out of
    /// date, and what it has said is not thrown away for a shell.
    #[allow(clippy::too_many_arguments)]
    fn pick_terminal(&mut self, pane: PaneId, who: &str, working: bool, said: bool, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_shell_kind(pane, who, working, said, cwd, window, cx);
    }

    /// The tile `Browser` was chosen for the Thread in `pane`: the pane becomes the Browser (`browser_view::pane`), in the same place, with the rules of the Terminal's tile (a
    /// Manager stays what it is, an agent at work is not cut, a Thread that has said something is left as it is). The plain shell that the pane is made of is hidden under what
    /// the browser draws, and the keyboard is in the page.
    #[allow(clippy::too_many_arguments)]
    fn pick_browser(&mut self, pane: PaneId, who: &str, working: bool, said: bool, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(new) = self.pick_shell_kind(pane, who, working, said, cwd, window, cx) {
            self.make_browser(new, window, cx);
        }
    }

    /// What the tiles that are no agent's have in common: the Thread in `pane` is replaced by a plain shell in the same pane and the same folder (`replace_with_shell`), unless the
    /// Thread is a Manager's, is at work or has said something. The pane that took its place is the answer.
    #[allow(clippy::too_many_arguments)]
    fn pick_shell_kind(&mut self, pane: PaneId, who: &str, working: bool, said: bool, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        if self.session.is_manager(pane) {
            self.say_why(pane, tr!(MANAGER_LINE).to_string(), true, cx);
            return None;
        }
        if working {
            let at_work = if who.trim().is_empty() { tr!("This agent").to_string() } else { who.trim().to_string() };
            self.say_why(pane, tr_f!("{at_work} is at work. {STOP_FIRST}", at_work = at_work, STOP_FIRST = tr!(STOP_FIRST)), true, cx);
            return None;
        }
        if said || !self.folder_is_there(cwd.as_deref(), cx) {
            return None;
        }
        self.replace_with_shell(pane, cwd, window, cx)
    }

    /// A plain shell in the place of the pane: the same tab, the same room, the same neighbours and mark, the keyboard where it was, and the old one
    /// ended. It is `replace_pane` (`forms.rs`) with no line typed into the new shell: a line that is empty is still a line to the server, which
    /// would take the shell for an agent that was started from here (`started_as_agent`) and wait for its prompt to type nothing. The one thing
    /// `replace_pane` does that this does not is to look for the session of an agent, which a shell has none of. Nor does the shell keep the command of
    /// the Thread it was (`remember_chat_command`), as the pane that takes a Thread's place for an agent's own screen does: no program of that Thread
    /// runs in it, and `Terminal::command_done` reads the first command that ends in a pane with such a line as the end of that Thread, so `devin`,
    /// which is not installed, made the shell the card `omp is not installed`. A shell is a shell whatever is typed into it; an agent that is run in it
    /// is met by the head's switch as in any other shell.
    fn replace_with_shell(&mut self, id: PaneId, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        self.replace_with_program(id, cwd, None, window, cx)
    }

    /// `replace_with_shell` with a line typed into the new shell: the agent's own screen (`pick_agent_as`). A line that starts an agent is the one thing that a shell is told, and the server
    /// notices it as it does for any pane that an agent is started in.
    fn replace_with_program(&mut self, id: PaneId, cwd: Option<PathBuf>, input: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let ix = self.tabs.iter().position(|tab| self.float.holds(tab, id))?;
        let given_name = self.panes.get(&id).and_then(|pane| pane.given_name.clone());
        let (mark, project, dims) = {
            let pane = self.panes.get(&id)?;
            let terminal = pane.terminal.read(cx);
            (pane.mark, pane.project.clone(), terminal.dimensions())
        };
        let old_parent = self.session.parent_pane(id);
        let children: Vec<PaneId> = self.panes.keys().copied().filter(|&child| child != id && self.session.parent_pane(child) == Some(id)).collect();
        super::panes::forget_pane_hud(&self.hud_key(id));
        self.idle_pane_gone(id);
        if let Some(old_pane) = self.panes.remove(&id)
            && let Some(chat) = &old_pane.chat
        {
            chat.read(cx).draft_save_now(cx);
            // Kept for the Thread's session; no pane is given the number of the one that is let go of (the shell has a number of its own), so it holds nothing.
            chat.read(cx).draft_forget_pane_number(cx);
        }
        let new = self.spawn_pane(cwd, input, window, cx);
        if let Some(created) = self.panes.get_mut(&new) {
            created.mark = mark;
            created.given_name = given_name;
            created.project = project;
            created.terminal.update(cx, |terminal, _| terminal.copy_dimensions(dims));
        }
        self.session.replace_pane(id, new);
        if let Some(parent) = old_parent {
            rail::set_parent(&(self.machine.clone(), new), Some((self.machine.clone(), parent)));
        }
        for child in children {
            rail::set_parent(&(self.machine.clone(), child), Some((self.machine.clone(), new)));
        }
        rail::set_parent(&(self.machine.clone(), id), None);
        let tab = &mut self.tabs[ix];
        tab.root.replace(id, new);
        self.float.replace(tab.id, id, new);
        if tab.focused == id {
            tab.focused = new;
        }
        self.card_moved(id, new);
        self.close_peek(window, cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        Some(new)
    }

    fn switch_skills(&self, pane: PaneId, entry: &catalogue::Entry, cwd: Option<&Path>, cx: &gpui_kit::App)
        -> Result<Option<(super::assistants::Of, BotSkills)>, ()>
    {
        let snapshot = self.assistants.store.inspect();
        if !crate::assistants::opening::readable(&snapshot) { return Err(()) }
        let Some(tie) = self.tie_of_pane(pane, &snapshot, cx) else {
            let terminal = self.panes.get(&pane).ok_or(())?.terminal.read(cx);
            if self.assistant_waits_for_tie(pane) || terminal.draft_scope().is_some_and(|scope| scope.starts_with("asst-"))
                || terminal.session().is_some_and(|id| snapshot.all().iter().flat_map(|one| &one.bindings)
                    .any(|tie| tie.is_active() && tie.conversation.as_deref() == Some(id))) { return Err(()) }
            return Ok(None);
        };
        let one = snapshot.get(&tie.assistant).ok_or(())?;
        let provider = crate::vendors::by_name(&entry.name).ok_or(())?.spec().key;
        if self.assistant_entry(provider).as_ref() != Some(entry) { return Err(()) }
        let skills = BotSkills::for_project(one, &tie.project, cwd.ok_or(())?, provider).ok_or(())?;
        Ok(Some((tie, skills)))
    }

    /// Keep the source pane and any unsent brief alive until installation
    /// succeeds. A cancelled or superseded switch leaves both untouched.
    #[allow(clippy::too_many_arguments)]
    fn with_switch_skills(&mut self, pane: PaneId, entry: catalogue::Entry, line: String, cwd: Option<PathBuf>,
        window: &mut Window, cx: &mut Context<Self>,
        ready: impl FnOnce(&mut Self, catalogue::Entry, String, Option<PathBuf>, &mut Window, &mut Context<Self>) + 'static)
    {
        let expected = match self.switch_skills(pane, &entry, cwd.as_deref(), cx) {
            Ok(None) => return ready(self, entry, line, cwd, window, cx),
            Ok(Some(expected)) => expected,
            Err(()) => {
                self.handoff_switch_over(pane, cx);
                return self.say_why(pane, tr!("Check the assistant's agent and Project, then try again.").to_owned(), true, cx);
            }
        };
        let source = move |ws: &Self, cx: &gpui_kit::App| {
            let held = ws.panes.get(&pane)?;
            let terminal = held.terminal.read(cx);
            let log = terminal.chat()?;
            if is_at_work(log) || ws.session.is_manager(pane) || !ws.is_switchable_thread(pane, cx) { return None }
            Some((held.terminal.entity_id(), log.items.mark(), log.session.clone(), terminal.cwd.clone().or_else(|| log.folder())))
        };
        let Some(before) = source(self, cx) else { return self.handoff_switch_over(pane, cx) };
        let context = self.switch_context(pane, &entry, &line, cwd.as_deref(), cx);
        let work = expected.1.prepare(self.assistants.store.clone(), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let installed = work.await;
            let _ = this.update_in(cx, |ws, window, cx| {
                if !installed || !ws.panes.contains_key(&pane) { return ws.handoff_switch_over(pane, cx) }
                if source(ws, cx) != Some(before)
                    || ws.switch_context(pane, &entry, &line, cwd.as_deref(), cx) != context
                    || ws.switch_skills(pane, &entry, cwd.as_deref(), cx).ok().flatten().as_ref() != Some(&expected)
                {
                    ws.handoff_switch_over(pane, cx);
                    return ws.say_why(pane, tr!("The Thread or its settings changed. Choose the agent again.").to_owned(), true, cx);
                }
                let Some(line) = access::restrict_line(expected.1.policy, line) else {
                    ws.handoff_switch_over(pane, cx);
                    return ws.say_why(pane, tr!("Check the assistant's agent and Project, then try again.").to_owned(), true, cx);
                };
                ws.cold_bot_pane(|ws| ready(ws, entry, line, cwd, window, cx));
            });
        }).detach();
    }

    /// `replace_chat_in_pane` for a switch to another agent. The messages that waited in the queue of the Thread that is let go of (sent while the agent was busy, or held back after a turn
    /// that failed) were that session's own, and the new agent's session knows none of them: they come back in the field of the Thread that takes its place, with their files, as a stop
    /// gives them back (`dropped_queue`), where they were lost with the old pane. An agent that is at work is not switched (`pick_agent_then`), so these are the ones that waited behind a
    /// turn that ended.
    #[allow(clippy::too_many_arguments)]
    fn replace_for_agent_switch(
        &mut self,
        pane: PaneId,
        line: &str,
        cwd: Option<PathBuf>,
        entry: &catalogue::Entry,
        items: &[(chat::Item, String)],
        note: String,
        prelude: Option<String>,
        first_prompt: Option<(String, Vec<String>, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let held = self.panes.get(&pane)?;
        let source = held.terminal.read(cx);
        if !self.switch_link_up(source) {
            self.handoff_switch_over(pane, cx);
            self.say_why(pane, launch::link_down().to_string(), true, cx);
            return None;
        }
        let waiting = super::forms::waiting_messages_of(source);
        let former = held.terminal.clone();
        let Some(new_pane) = self.replace_chat_in_pane(pane, line, cwd.clone(), entry.name.clone(), items, note, prelude, first_prompt, window, cx) else {
            self.handoff_switch_over(pane, cx);
            return None;
        };
        // Move the log only after the pane was replaced. A refusal leaves its
        // live conversation, queue, attachments and cancellation state intact.
        if let Some(mut original) = former.update(cx, |terminal, _| terminal.take_switch_history()) {
            let log = &mut original.log;
            if let Some(at) = log.early_row() {
                log.items.remove(at);
                log.early_words = None;
            }
            for _ in 0..waiting.len() {
                log.apply(chat::Event::Unqueued { at: 0 });
            }
            if !log.over {
                log.apply(chat::Event::Over);
            }
            log.ready = false;
            self.watch_launch(new_pane, original, cwd, entry.id.clone(), cx);
        }
        if !waiting.is_empty()
            && let Some(chat) = self.panes.get(&new_pane).and_then(|held| held.chat.clone())
        {
            chat.update(cx, |chat, cx| chat.take_back_waiting(&waiting, window, cx));
        }
        Some(new_pane)
    }

    /// The Thread in `pane`, which has said something, goes on with `entry` in the same pane: the session of the old agent ends (its file is left
    /// as it is, and it stays in the list of sessions), the new agent starts in the same folder, the old messages stay above a quiet note
    /// (`Continued with Codex \u{b7} Summary`), and the new agent's first message is the pointer to the brief that a hand-off writes, exactly as it
    /// writes it (`handoff::first_prompt`), which the Thread shows as a small folded card. The brief is made from what the switch of what goes along says.
    #[allow(clippy::too_many_arguments)]
    fn continue_in_place(&mut self, pane: PaneId, entry: catalogue::Entry, line: String, cwd: Option<PathBuf>, wish: bool, (then, switch): (Then, Switch), window: &mut Window, cx: &mut Context<Self>) {
        if !self.folder_is_there(cwd.as_deref(), cx) {
            return;
        }
        let Some((items, who, session, kept, kept_from, last_voice, source)) = self.panes.get(&pane).and_then(|held| {
            let log = held.terminal.read(cx).chat()?;
            // What stays above the note is each row with the agent that said it: a Thread that went on before has more than one voice.
            // The first held message can already have a visible row. The composer
            // carries it with its files. It has not been sent or approved for the brief.
            let items = pending::sent_history(&log.items, log.early_row());
            let seed = crate::chat_restart::seed_for_switch(&items);
            let kept = seed.by_authors(log);
            let source = (held.terminal.entity_id(), log.items.mark(), log.who.clone(), log.early_row(), log.over, log.ready, log.session.clone());
            Some((items, log.who.clone(), log.session.clone(), kept, seed.from, log.voices.last().map(|(_, name)| name.clone()), source))
        }) else {
            return;
        };
        let mut visits = self.visits_of(pane, cx);
        // A Thread that has no agent of its own yet (one that was imported from a file) names the agent that said its rows last.
        let from_name = self
            .source_of_pane(pane, cx)
            .map(|source| source.product.name().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| match (who.trim(), last_voice) {
                ("", Some(voice)) if !voice.trim().is_empty() => voice.trim().to_string(),
                ("", _) => tr!("This agent").to_string(),
                (who, _) => who.to_string(),
            });
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        let chat = self.panes.get(&pane).and_then(|held| held.chat.clone());
        // An ask for a card is numbered here, where the window begins to answer it (a press that the door refused above is none): the answer comes back with the number, and only the newest ask's is shown. What a look
        // begins with is taken with the number, before what is chosen is read just below. A switch is numbered where it is begun, further down.
        let request = Request::next();
        if then == Then::Show
            && let Some(chat) = &chat
        {
            chat.update(cx, |chat, _| chat.handoff_asked(request));
        }
        let (mode, extras) = self.handoff_choice(pane, cx);
        let mut extras = handoff::Extras { reads_threads: self.thread_reads_threads(&line, cwd.as_deref()), ..extras };
        // What the person approved on the card of what this agent would receive is held against what is made now, and what they pinned or left out is what is made with. A switch that no card
        // was shown for has nothing pinned and nothing left out, whatever a card that was put away had.
        let approval = match (then, &chat) {
            (Then::Switch, Some(chat)) => chat.update(cx, |chat, _| chat.take_handoff_approval(&entry.id)),
            _ => None,
        };
        match (then, &approval) {
            (Then::Switch, Some(approved)) => extras.choices = approved.choices.clone(),
            (Then::Switch, None) => extras.choices = Default::default(),
            (Then::Show, _) => {}
        }
        // The agent that leaves has a stay in the Thread now: where it began, what it had seen when it left, and which files it changed. A switch to the agent that leaves is no return to it.
        let (leaving, going) = (return_trip::agent_key(&from_name), return_trip::agent_key(&entry.name));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| i64::try_from(since.as_secs()).unwrap_or(0)).unwrap_or(0);
        if let Some(stay) = back::departure(&leaving, session.as_deref(), &items, &kept_from, now) {
            visits.leave(stay);
        }
        let mut brief = Brief::from(&handoff::View {
            origin: Origin { product: from_name.clone(), session, folder: folder.clone(), branch: None },
            items: &items,
            changed: &[],
        });
        // Nothing was asked that a brief could carry (only a thing the agent did): the old messages stay and the new agent starts with nothing to read.
        if brief.asks == 0 && brief.last.is_empty() {
            if then == Then::Show {
                self.handoff_preview_ready(pane, request, switch, None, window, cx);
                return;
            }
            self.with_switch_skills(pane, entry, line, cwd, window, cx, move |ws, entry, line, cwd, window, cx| {
                let new_pane = ws.replace_for_agent_switch(pane, &line, cwd, &entry, &kept, String::new(), None, None, window, cx);
                if let Some(new_pane) = new_pane { ws.keep_visits(new_pane, visits, cx); }
                ws.switched_into(new_pane, &entry, &line, (wish, false), window, cx);
            });
            return;
        }
        let (branch_dir, handoffs_dir, to_name, from_for_file) = (cwd.clone(), crate::config::data_dir().join("handoffs"), entry.name.clone(), from_name.clone());
        // What the agent that is gone back to is asked: the rows that the switch carries, and whether its card says that it comes back to a session (the disk is looked at off the window's thread).
        let (rows, can_go, reads_threads) = (kept.iter().map(|(item, _)| item.clone()).collect::<Vec<_>>(), going != leaving && return_trip::can_go_back(&line, &entry.name), extras.reads_threads);
        // What must be the same at the look and at the go besides the words, and what the card is told again if it is not.
        let context = self.switch_context(pane, &entry, &line, cwd.as_deref(), cx);
        // What was written down for this work is asked for in the one place that the card and the switch both make their words (below), for this Project and this account, and held against what the person saw.
        let (ask, keeper) = (self.recall_ask(pane, &entry, cwd.as_deref(), cx), self.assistants.keeper.clone());
        let (approved, chosen) = (approval.as_ref().map(|approved| approved.fingerprint), extras.choices.clone());
        // A switch is begun once: a second press, or a second `Switch to ...`, while this one is being made is none (a card that only shows is not a switch).
        if then == Then::Switch && !chat.as_ref().is_none_or(|chat| chat.update(cx, |chat, _| chat.begin_handoff_switch())) {
            return;
        }
        // The switch is the newest ask for the card from here: where the payload that it made is not the one that was approved, the card is shown again only if the person has asked for nothing newer since.
        if then == Then::Switch
            && let Some(chat) = &chat
        {
            chat.update(cx, |chat, _| chat.handoff_asked(request));
        }
        let pending = pending::Pending { source, context: context.clone() };
        cx.spawn_in(window, async move |this, cx| {
            let (payload, files, plan, visits, goes, waiting) = cx
                .background_executor()
                .spawn(async move {
                    brief.origin.branch = branch_dir.as_deref().and_then(handoff::branch_of);
                    let origin = brief.origin.clone();
                    let plan = if going == leaving {
                        back::Plan { start: back::Start::First, delta: None }
                    } else {
                        back::plan_for(
                            &going,
                            &visits,
                            &rows,
                            can_go,
                            |id| return_trip::file_is_there(&to_name, id, branch_dir.as_deref()),
                            |unseen, touched| back::delta_markdown(origin, unseen, touched, reads_threads, handoff::DEFAULT_LIMIT),
                        )
                    };
                    // The one place that the words are made: the card shows this payload, and the switch sends it. What was written down is read again here, at the look and at the go, and what the person left out of this
                    // switch is what is left out: the same selection for both, and a change in between is a different payload.
                    let extras = handoff::Extras { recall: handoff::recall::pick_from(&*keeper, &ask, &extras.choices.left), ..extras };
                    let basis = handoff::payload::Basis { brief: &brief, mode, extras: &extras, limit: handoff::DEFAULT_LIMIT, to: &to_name, trip: &plan, context: &context };
                    let payload = handoff::payload::prepare(&basis);
                    // A returning agent is told the payload's own words, which carry what was written down for the work as well as what happened since.
                    let plan = if matches!(payload.route, handoff::payload::Route::Resume { .. }) { back::Plan { delta: payload.delta.clone(), ..plan } } else { plan };
                    // Only a switch that goes on writes anything, and it goes on only with the payload that was approved, where one was.
                    let goes = then == Then::Switch && payload.is_sendable() && approved.is_none_or(|approved| approved == payload.fingerprint);
                    let stamp = u64::try_from(now).unwrap_or(0);
                    let saved = if goes { handoff::save(&handoffs_dir, &from_for_file, &to_name, &payload.markdown, stamp).ok() } else { None };
                    let delta_saved = if goes { plan.delta.as_deref().and_then(|text| handoff::save(&handoffs_dir, &from_for_file, &to_name, text, stamp).ok()) } else { None };
                    // The files that hold what was written down are kept with the choice that made them, to be made again if that is taken back before the agent reads them (`handoff::waiting`).
                    let waiting = goes.then(|| {
                        let mut waiting = handoff::waiting::Waiting::new(ask.clone(), extras.choices.left.clone(), payload.recall.clone());
                        if let Some(path) = &saved {
                            waiting.holds(path, &payload.markdown);
                        }
                        if let (Some(path), Some(text)) = (&delta_saved, plan.delta.as_deref()) {
                            waiting.holds(path, text);
                        }
                        waiting
                    });
                    let files = pending::BriefFiles::new(saved, delta_saved);
                    (payload, files, plan, visits, goes, waiting)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // A late answer may already have ended by now. Checking only for a busy
                // agent would replace its completed work with the earlier snapshot.
                let current = this.panes.get(&pane).and_then(|held| {
                    let terminal = held.terminal.read(cx);
                    let log = terminal.chat()?;
                    let folder = terminal.cwd.clone().or_else(|| log.folder());
                    Some(((held.terminal.entity_id(), log.items.mark(), log.who.clone(), log.early_row(), log.over, log.ready, log.session.clone()), folder))
                });
                let Some((source, folder_now)) = current else {
                    if then == Then::Switch {
                        this.handoff_switch_over(pane, cx);
                    }
                    return;
                };
                if !pending.accepts(source, || {
                    let merged = catalogue::merged(&this.config);
                    let target = merged.entries.iter().find(|candidate| candidate.id == entry.id)?;
                    if target != &entry || folder_now != cwd || this.session.is_manager(pane) || !this.is_switchable_thread(pane, cx) {
                        return None;
                    }
                    if let Some(model) = switch.model.as_deref()
                        && !wish && !model_goes_along(target, model)
                    {
                        return None;
                    }
                    if !catalogue::standing(target, &agents::search_dirs_within(), &this.found).can_start() {
                        return None;
                    }
                    Some(this.switch_context(pane, target, &line, folder_now.as_deref(), cx))
                }) {
                    if then == Then::Switch {
                        this.handoff_switch_over(pane, cx);
                    }
                    if let Some(chat) = &chat
                        && !chat.update(cx, |chat, _| chat.handoff_answer_wanted(request))
                    {
                        return;
                    }
                    this.say_why(pane, tr!("The Thread or its settings changed. Choose the agent again.").to_string(), true, cx);
                    return;
                }
                match (then, goes) {
                    (Then::Show, _) => this.handoff_preview_ready(pane, request, switch, Some(payload), window, cx),
                    (Then::Switch, false) => this.handoff_preview_changed(pane, request, switch, payload, chosen, window, cx),
                    (Then::Switch, true) => {
                        this.with_switch_skills(pane, entry, line, cwd, window, cx, move |this, entry, line, cwd, window, cx| {
                            // A newer preview or dismissal revokes this selection even if the transcript is identical.
                            let selected = chat.as_ref().is_none_or(|chat| chat.update(cx, |chat, _| chat.handoff_answer_wanted(request)));
                            if !pending::may_install(selected, || this.folder_is_there(cwd.as_deref(), cx)) {
                                this.handoff_switch_over(pane, cx);
                                return;
                            }
                            let trip = return_trip::Trip { visits, plan, delta_saved: files.delta.clone(), now };
                            let markdown = payload.markdown;
                            this.finish_continue(pane, entry, line, cwd, kept, mode, (from_name, folder), (markdown, files), (trip, waiting), wish, window, cx)
                        });
                    }
                }
            });
        })
        .detach();
    }

    /// The brief is there: the pane is given the new agent, the old messages and the note, and the pointer to the brief is said to the agent once it is up.
    #[allow(clippy::too_many_arguments)]
    fn finish_continue(
        &mut self,
        pane: PaneId,
        entry: catalogue::Entry,
        line: String,
        cwd: Option<PathBuf>,
        kept: Vec<(chat::Item, String)>,
        mode: HandoffMode,
        (from_name, folder): (String, String),
        (markdown, files): (String, pending::BriefFiles),
        (trip, waiting): (Trip, Option<handoff::waiting::Waiting>),
        wish: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The pane may have been closed while the brief was made, and a turn may have begun in it: a pane that is gone is not switched, and a turn
        // that is at work is not cut.
        match self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat()) {
            None => return,
            Some(log) if is_at_work(log) => {
                self.say_why(pane, tr_f!("{from_name} is at work. {STOP_FIRST}", from_name = from_name, STOP_FIRST = tr!(STOP_FIRST)), true, cx);
                self.handoff_switch_over(pane, cx);
                return;
            }
            Some(_) => {}
        }
        let saved = &files.whole;
        let prompt = match saved {
            Some(path) => handoff::first_prompt(&from_name, &folder, Where::File(path)),
            None => handoff::first_prompt(&from_name, &folder, Where::Inline(&markdown)),
        };
        let unsent = unsent_brief_words(saved.as_deref());
        // The stays of the agents that were in the Thread go on with it, with the one that this switch ends (`handoff::back`).
        let Trip { visits, plan, delta_saved, now } = trip;
        // Where the last turn ended well and nothing waits in the field, the new agent has nothing to answer yet: the pointer goes as the first part of
        // the person's next message, and the field is ready at once (`quiet_switch`).
        let quiet = self.switch_is_quiet(pane, cx);
        // An agent that was in the Thread is gone back to in its own session where it can be: it begins there, and it is told what it has not seen (`say_back_when_up`, once it is up and has said which
        // session it is in). Otherwise the switch begins a new session as it always did, and the note says why where the agent had been in the Thread before.
        let back_to = match &plan.start {
            back::Start::Back(stay) => stay.session.as_deref().and_then(|session| return_trip::line_back(&line, &entry.name, session).map(|go| (go, session.to_string()))),
            back::Start::First | back::Start::Fresh(_) => None,
        };
        // What the Thread says of the start, as a quiet note: which session it is in, and when it was left, or why a new one was begun. An agent that was never in the Thread says nothing more than it always did.
        let told = plan.start.note(&entry.name, now, crate::os_time::utc_offset(std::time::SystemTime::now()));
        let resumes = back_to.is_some();
        let new_pane = if let Some((go, asked)) = back_to {
            let trip = return_trip::Return {
                key: return_trip::agent_key(&entry.name),
                asked: asked.clone(),
                back_note: told.unwrap_or_default(),
                fresh_note: back::fresh_note(&entry.name, Why::Refused),
                delta: plan.delta.as_deref().map(|text| (return_trip::delta_prompt(&from_name, &folder, text, delta_saved.as_deref()), unsent_brief_words(delta_saved.as_deref()))),
                whole: (prompt, unsent),
                quiet,
            };
            let new_pane = self.replace_for_agent_switch(pane, &go, cwd, &entry, &kept, String::new(), None, None, window, cx);
            if let Some(new_pane) = new_pane {
                if let Some(terminal) = self.panes.get(&new_pane).map(|held| held.terminal.clone()) {
                    terminal.update(cx, |terminal, _| terminal.goes_back_to(&asked));
                }
                self.say_back_when_up(new_pane, trip, window, cx);
            }
            new_pane
        } else {
            let note = match (&plan.start, told) {
                // The agent had a session to go back to and the line that goes back to it could not be made.
                (back::Start::Back(_), _) => back::fresh_note(&entry.name, Why::NoSession),
                (_, Some(note)) => note,
                (_, None) => format!("{CONTINUED}{} \u{b7} {}", entry.name, mode.word()),
            };
            if quiet {
                let prelude = handoff::quiet_prelude(&prompt);
                self.replace_for_agent_switch(pane, &line, cwd, &entry, &kept, note, Some(prelude), None, window, cx)
            } else {
                self.replace_for_agent_switch(pane, &line, cwd, &entry, &kept, note, None, Some((prompt, Vec::new(), unsent)), window, cx)
            }
        };
        // The brief is a file that the agent reads later: what was written down for the work may be taken back before it does (`handoff_waiting.rs`).
        if let Some(new_pane) = new_pane {
            files.commit();
            self.keep_visits(new_pane, visits, cx);
            if let Some(waiting) = waiting {
                self.hold_hand_off(new_pane, waiting);
            }
        }
        self.switched_into(new_pane, &entry, &line, (wish, resumes), window, cx);
    }
}

/// Whether `model`, the value of a row of the first menu's tab of the agent `entry`, goes along with the switch to it: the card of the agent names a flag that starts it
/// with a model, and the window saw the agent list that very value in this run (`chat_ui::agent_tabs::carries`). A value that is not carried is never put on the line,
/// and the agent starts at its own default. The line is a Thread's, which asks for the model by `cursio acp --model` and never by a flag of the agent's own program, so the
/// card's flag is read as it stands: which line of OpenCode is on the computer changes what its own screen takes (`screen_words_on`) and nothing of this.
pub(super) fn model_goes_along(entry: &catalogue::Entry, model: &str) -> bool {
    let Some(vendor) = crate::vendors::by_name(&entry.name) else { return false };
    let spec = vendor.spec();
    crate::chat_ui::agent_tabs::carries(spec.terminal_model_flag.is_some(), crate::small_jobs::is_listed(spec.key, model))
}

/// The agents of a list of rows that are on, each with whether it asks to sign in: an agent is on where it is ready, only found, or waits for a sign-in (one whose check failed is not),
/// and it asks where its state says so or where it said so itself (`signed_out`, by its name). Decided from how the agent stood and never from the word of its row, which is said in the
/// person's own language and for the eye.
fn on_by_state(rows: &[AgentRow], state_of: &dyn Fn(&AgentRow) -> catalogue::State, signed_out: &[String]) -> Vec<(String, bool)> {
    rows.iter()
        .filter_map(|row| match state_of(row) {
            catalogue::State::NeedsSignIn => Some((row.name.clone(), true)),
            catalogue::State::Ready | catalogue::State::Found => Some((row.name.clone(), signed_out.iter().any(|who| agents::same_agent(who, &row.name)))),
            catalogue::State::Failed(_) | catalogue::State::NotFound => None,
        })
        .collect()
}

#[cfg(test)]
mod on_tests;

// What a test says is on (`on_in_test`), for the window of its own thread: a build for a test has none on until it is said, so that what is installed on the computer that runs the test does not change what it draws.
#[cfg(test)]
thread_local! {
    static ON_IN_TEST: std::cell::RefCell<Vec<(String, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `on_in_test` hands back: while it is held, `Workspace::agents_on` says what the test said.
#[cfg(test)]
pub(super) struct OnInTest;

#[cfg(test)]
impl Drop for OnInTest {
    fn drop(&mut self) {
        ON_IN_TEST.with(|on| on.borrow_mut().clear());
    }
}

/// For a test of the foot of the tab list or of the line under the field: these agents are on (each with whether it asks to sign in) while what this returns is held.
#[cfg(test)]
pub(super) fn on_in_test(agents: &[(&str, bool)]) -> OnInTest {
    ON_IN_TEST.with(|on| *on.borrow_mut() = agents.iter().map(|(who, out)| (who.to_string(), *out)).collect());
    OnInTest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::State as Standing;
    #[cfg(feature = "offscreen")]
    use gpui_kit::TestAppContext;

    fn entry(id: &str, kind: EntryKind) -> catalogue::Entry {
        catalogue::Entry {
            id: id.to_string(),
            name: id.to_string(),
            kind,
            command: vec![id.to_string()],
            how_to_install: Vec::new(),
            homepage: String::new(),
            auth: Vec::new(),
            notes: String::new(),
            cwd: None,
            needs: id.to_string(),
            own: false,
        }
    }

    fn saved(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter().map(|(project, agent)| (project.to_string(), agent.to_string())).collect()
    }

    #[test]
    fn the_last_agent_of_a_project_is_the_one_noted_there_and_the_latest_is_first() {
        let mut last = LastAgents::default();
        assert_eq!(last.of(Path::new("/work/a")), None);
        assert!(last.note(Path::new("/work/a"), "codex"));
        assert!(last.note(Path::new("/work/b"), "gemini-cli"));
        assert_eq!(last.of(Path::new("/work/a")), Some("codex"));
        assert_eq!(last.of(Path::new("/work/b")), Some("gemini-cli"));
        assert_eq!(last.saved(), saved(&[("/work/b", "gemini-cli"), ("/work/a", "codex")]), "the latest is first");
        // The same word again is no change; another agent in the same project takes the place, and the project moves to the front.
        assert!(!last.note(Path::new("/work/b"), "gemini-cli"));
        assert!(last.note(Path::new("/work/a"), "claude-code"));
        assert_eq!(last.saved(), saved(&[("/work/a", "claude-code"), ("/work/b", "gemini-cli")]));
        assert_eq!(last.of(Path::new("/work/c")), None, "a project that was never noted has none");
    }

    #[test]
    fn what_is_kept_is_read_back_whole_and_a_hand_written_file_is_taken_as_it_is_read_elsewhere() {
        let kept = saved(&[("/work/a", "codex"), ("/work/b", "claude-code"), ("/work/a", "gemini-cli"), ("", "codex"), ("/work/c", "  ")]);
        let last = LastAgents::from_saved(&kept);
        assert_eq!(last.saved(), saved(&[("/work/a", "codex"), ("/work/b", "claude-code")]), "the first row of a project, none with no project or no agent");
        assert_eq!(LastAgents::from_saved(&last.saved()), last, "and saving it and reading it again changes nothing");
        let many: Vec<(String, String)> = (0..MOST + 25).map(|n| (format!("/p/{n}"), "codex".to_string())).collect();
        assert_eq!(LastAgents::from_saved(&many).saved().len(), MOST, "no more are kept than the memory holds");
    }

    #[test]
    fn a_project_with_a_hostile_name_is_kept_and_found_as_it_is() {
        let mut last = LastAgents::default();
        for name in ["", " ", "/", "/a b/\u{1f600}", "/\u{202e}evil/\u{0}x", "\u{2764}\u{fe0f}"] {
            let project = Path::new(name);
            let changed = last.note(project, "codex");
            assert_eq!(changed, !name.is_empty(), "{name:?}");
            if changed {
                assert_eq!(last.of(project), Some("codex"), "{name:?}");
            }
        }
        assert!(!last.note(Path::new("/work"), ""), "an agent with no name is not noted");
        assert!(!last.note(Path::new("/work"), "   "), "nor one of spaces");
        assert_eq!(last.of(Path::new("/work")), None);
    }

    fn standing_of<'a>(states: &'a [(&'a str, Standing)]) -> impl Fn(&catalogue::Entry) -> Standing + 'a {
        move |entry| states.iter().find(|(id, _)| *id == entry.id).map(|(_, state)| state.clone()).unwrap_or(Standing::NotFound)
    }

    #[test]
    fn a_new_thread_takes_the_last_agent_of_the_project_else_the_default_else_the_first_that_is_ready() {
        let entries = [entry("claude-code", EntryKind::Acp), entry("codex", EntryKind::Acp), entry("gemini-cli", EntryKind::Acp)];
        let states = [("claude-code", Standing::Found), ("codex", Standing::Ready), ("gemini-cli", Standing::Found)];
        let state_of = standing_of(&states);
        let plain = Config::default();
        let named = Config { default_chat_agent: Some("Gemini-CLI".into()), ..Config::default() };
        let id = |chosen: Option<&catalogue::Entry>| chosen.map(|entry| entry.id.clone());
        // Nothing noted: the config's agent, else the one that is ready.
        assert_eq!(id(agent_for_new_thread(&entries, named.default_chat_agent.as_deref(), None, None, &state_of)), Some("gemini-cli".to_string()));
        assert_eq!(id(agent_for_new_thread(&entries, plain.default_chat_agent.as_deref(), None, None, &state_of)), Some("codex".to_string()), "the first that is ready");
        // Noted in this project: it wins over the config's, and over the ready one.
        assert_eq!(id(agent_for_new_thread(&entries, named.default_chat_agent.as_deref(), Some("claude-code"), None, &state_of)), Some("claude-code".to_string()));
        assert_eq!(id(agent_for_new_thread(&entries, plain.default_chat_agent.as_deref(), Some("claude-code"), None, &state_of)), Some("claude-code".to_string()));
        // Noted, and gone since (not in the catalogue, or its program is not found any more): the rule goes on as if nothing was noted.
        assert_eq!(id(agent_for_new_thread(&entries, named.default_chat_agent.as_deref(), Some("aider"), None, &state_of)), Some("gemini-cli".to_string()));
        let gone = [("claude-code", Standing::NotFound), ("codex", Standing::Ready), ("gemini-cli", Standing::Found)];
        assert_eq!(id(agent_for_new_thread(&entries, plain.default_chat_agent.as_deref(), Some("claude-code"), None, &standing_of(&gone))), Some("codex".to_string()));
        // An empty word is no word.
        assert_eq!(id(agent_for_new_thread(&entries, plain.default_chat_agent.as_deref(), Some("  "), None, &state_of)), Some("codex".to_string()));
    }

    /// One row of the rule's table: what the project remembers, what the config names, what was used last anywhere, who can be started (the
    /// catalogue is `claude-code`, `codex`, `gemini-cli` in that order, and an agent that is not listed is not found), and the agent that is taken.
    struct Case {
        project: Option<&'static str>,
        config: Option<&'static str>,
        anywhere: Option<&'static str>,
        ready: &'static [&'static str],
        takes: Option<&'static str>,
    }

    const CASE: Case = Case { project: None, config: None, anywhere: None, ready: &["claude-code", "codex", "gemini-cli"], takes: None };

    #[test]
    fn a_new_thread_in_a_project_with_no_memory_takes_what_was_used_last_anywhere_and_not_the_first_of_the_list() {
        let entries = [entry("claude-code", EntryKind::Acp), entry("codex", EntryKind::Acp), entry("gemini-cli", EntryKind::Acp), entry("aider", EntryKind::TerminalOnly)];
        let table = [
            // Nothing remembered anywhere: the config's agent, else the first that is ready (the rule as it was).
            Case { takes: Some("claude-code"), ..CASE },
            Case { config: Some("gemini-cli"), takes: Some("gemini-cli"), ..CASE },
            Case { config: Some("codex"), ready: &["claude-code", "gemini-cli"], takes: Some("claude-code"), ..CASE },
            // The person's own case: his folder has no memory and Codex was used last in another window. Codex, not the first of the list.
            Case { anywhere: Some("codex"), takes: Some("codex"), ..CASE },
            Case { anywhere: Some("claude-code"), takes: Some("claude-code"), ..CASE },
            // What was used last anywhere is above the config's agent...
            Case { anywhere: Some("codex"), config: Some("gemini-cli"), takes: Some("codex"), ..CASE },
            // ...and below the project's own memory.
            Case { project: Some("gemini-cli"), anywhere: Some("codex"), takes: Some("gemini-cli"), ..CASE },
            Case { project: Some("gemini-cli"), anywhere: Some("codex"), config: Some("claude-code"), takes: Some("gemini-cli"), ..CASE },
            Case { project: Some("codex"), anywhere: Some("codex"), takes: Some("codex"), ..CASE },
            // An agent that cannot be started is skipped at every step, and the rule goes on to the next one.
            Case { project: Some("gemini-cli"), anywhere: Some("codex"), ready: &["claude-code", "codex"], takes: Some("codex"), ..CASE },
            Case { project: Some("gemini-cli"), anywhere: Some("codex"), config: Some("claude-code"), ready: &["claude-code"], takes: Some("claude-code") },
            Case { anywhere: Some("codex"), config: Some("gemini-cli"), ready: &["claude-code", "gemini-cli"], takes: Some("gemini-cli"), ..CASE },
            Case { anywhere: Some("codex"), ready: &["gemini-cli", "claude-code"], takes: Some("claude-code"), ..CASE },
            Case { project: Some("codex"), anywhere: Some("codex"), config: Some("gemini-cli"), ready: &["claude-code"], takes: Some("claude-code") },
            // One that is not in the catalogue at all, or that has no Thread of its own (only its own screen), is no step of the rule.
            Case { project: Some("opencode"), anywhere: Some("opencode"), config: Some("gemini-cli"), takes: Some("gemini-cli"), ..CASE },
            Case { anywhere: Some("aider"), ready: &["aider", "codex"], takes: Some("codex"), ..CASE },
            Case { project: Some("aider"), anywhere: Some("codex"), ready: &["aider", "codex"], takes: Some("codex"), ..CASE },
            // An empty or blank word is no word.
            Case { project: Some("  "), anywhere: Some("codex"), takes: Some("codex"), ..CASE },
            Case { project: Some(""), anywhere: Some(" "), config: Some("gemini-cli"), takes: Some("gemini-cli"), ..CASE },
            Case { anywhere: Some(" codex "), takes: Some("codex"), ..CASE },
            // With none that can be started there is none, whatever was remembered.
            Case { project: Some("codex"), anywhere: Some("claude-code"), config: Some("gemini-cli"), ready: &[], takes: None },
        ];
        for (n, case) in table.iter().enumerate() {
            let states: Vec<(&str, Standing)> = ["claude-code", "codex", "gemini-cli", "aider"]
                .into_iter()
                .map(|id| (id, if case.ready.contains(&id) { Standing::Ready } else { Standing::NotFound }))
                .collect();
            let state_of = standing_of(&states);
            let taken = agent_for_new_thread(&entries, case.config, case.project, case.anywhere, &state_of).map(|chosen| chosen.id.as_str());
            assert_eq!(taken, case.takes, "row {n}: project {:?}, config {:?}, anywhere {:?}, ready {:?}", case.project, case.config, case.anywhere, case.ready);
        }
    }

    #[test]
    fn the_agent_used_last_anywhere_is_the_first_row_of_the_memory_and_moves_with_each_note() {
        let mut last = LastAgents::default();
        assert_eq!(last.latest(), None, "nothing was used yet");
        assert!(last.note(Path::new("/work/a"), "codex"));
        assert_eq!(last.latest(), Some("codex"));
        assert!(last.note(Path::new("/work/b"), "gemini-cli"));
        assert_eq!(last.latest(), Some("gemini-cli"), "the latest note, in whatever project it was made");
        assert!(last.note(Path::new("/work/a"), "claude-code"));
        assert_eq!(last.latest(), Some("claude-code"), "a project that is noted again goes to the front");
        assert!(!last.note(Path::new("/work/a"), "claude-code"));
        assert_eq!(last.latest(), Some("claude-code"), "the same word again changes nothing");
        assert_eq!(LastAgents::from_saved(&last.saved()).latest(), Some("claude-code"), "and it is what a window saves and reads back for the next one");
    }

    // A789a: `pi` was the project's last agent and asked to sign in; every new Thread took it again and showed the same card. An agent that waits for a sign-in is passed over
    // while another can be started, and is taken only where none can, as before.
    #[test]
    fn an_agent_that_waits_for_a_sign_in_is_passed_over_while_another_can_be_started_and_taken_where_none_can() {
        let entries = [entry("pi", EntryKind::Acp), entry("claude-code", EntryKind::Acp), entry("codex", EntryKind::Acp)];
        let take = |states: &[(&str, Standing)], named: Option<&str>, last: Option<&str>, anywhere: Option<&str>| {
            agent_for_new_thread(&entries, named, last, anywhere, &standing_of(states)).map(|entry| entry.id.clone())
        };
        let (pi, claude) = (Some("pi".to_string()), Some("claude-code".to_string()));
        let one_ready = [("pi", Standing::NeedsSignIn), ("claude-code", Standing::Ready), ("codex", Standing::Found)];
        assert_eq!(take(&one_ready, None, Some("pi"), None), claude, "the project's last agent asked to sign in: the next Thread goes to the one that is ready");
        assert_eq!(take(&one_ready, None, None, Some("pi")), claude, "so it does where it was used last in another project or window");
        assert_eq!(take(&one_ready, None, Some("pi"), Some("pi")), claude, "in both");
        // No memory at all: an agent that is only found is a better first Thread than one that is known to ask for a sign-in (the list ranks them the other way round).
        let only_found = [("pi", Standing::NeedsSignIn), ("claude-code", Standing::Found), ("codex", Standing::NotFound)];
        assert_eq!(take(&only_found, None, None, None), claude, "the same card is not the first choice of a folder with no memory either");
        // The one that waits is all there is: it is taken, and the person signs in as before.
        let alone = [("pi", Standing::NeedsSignIn), ("claude-code", Standing::NotFound), ("codex", Standing::NotFound)];
        assert_eq!(take(&alone, None, Some("pi"), None), pi, "no other agent can be started");
        assert_eq!(take(&alone, None, None, None), pi);
        // The agent that the settings name is the person's own word, and stays one: a new Thread takes it, card or not.
        assert_eq!(take(&one_ready, Some("pi"), None, None), pi, "named in the settings");
        assert_eq!(take(&one_ready, Some("pi"), Some("pi"), None), pi);
        // An agent that is signed in is as it was: the last one still wins over the one that is ready.
        let signed_in = [("pi", Standing::Ready), ("claude-code", Standing::Ready), ("codex", Standing::Found)];
        assert_eq!(take(&signed_in, None, Some("pi"), None), pi, "the rule is unchanged for an agent that is fine");
    }

    /// A Thread's log with `events` told to it, in order.
    fn heard(events: Vec<chat::Event>) -> chat::ChatLog {
        let mut log = chat::ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    /// The card that says `pi` is not signed in (`Shape::sign_in`), asked as number `id`.
    fn sign_in_card(id: u64) -> chat::Event {
        chat::Event::Ask {
            id,
            what: chat::AskKind::Question,
            title: "pi is not signed in".into(),
            details: Vec::new(),
            offers: vec!["Sign in".into()],
            shape: chat::Shape { sign_in: true, ..chat::Shape::default() },
        }
    }

    // MENDED to a new fact (his A1273, 2026-12-06): a way chosen on the card is NO proof of a sign-in (Gemini's own screen printed that Google refuses the account after the browser
    // said the sign-in had succeeded), so the Thread still asks to be signed in after one was chosen. The old pin read a chosen way as a sign-in that was gone through.
    #[test]
    fn a_thread_that_ended_at_the_sign_in_card_is_read_from_its_log() {
        let asks = |events: Vec<chat::Event>| {
            let mut log = heard(events);
            log.who = "pi".into();
            super::sign_in_memory::sight_of(&log).is_some_and(|sight| sight.asking)
        };
        assert!(!asks(Vec::new()), "a Thread with nothing in it asks for nothing");
        assert!(asks(vec![sign_in_card(1)]), "the card has no answer");
        assert!(asks(vec![sign_in_card(1), chat::Event::Answered { id: 1, label: None, ok: false }]), "left with Escape: no way was chosen, and the agent is still not signed in");
        assert!(
            asks(vec![sign_in_card(1), chat::Event::Answered { id: 1, label: Some("Sign in".into()), ok: true }]),
            "a way was chosen: that is no proof of a sign-in, and the next Thread still steps aside until the agent has said something"
        );
        let again = vec![sign_in_card(1), chat::Event::Answered { id: 1, label: Some("Sign in".into()), ok: true }, sign_in_card(2)];
        assert!(asks(again), "the sign-in failed and the card came again: it is the newest sign of the agent");
        assert!(!asks(vec![sign_in_card(1), chat::Event::Said { text: "Hello".into(), fresh: true }]), "the agent said something after the card: it is signed in");
    }

    #[test]
    fn an_agent_with_only_its_own_screen_is_never_the_one_for_a_thread_and_with_none_found_there_is_none() {
        let entries = [entry("aider", EntryKind::TerminalOnly), entry("codex", EntryKind::Acp)];
        let all = [("aider", Standing::Ready), ("codex", Standing::NotFound)];
        let state_of = standing_of(&all);
        let config = Config::default();
        assert!(agent_for_new_thread(&entries, config.default_chat_agent.as_deref(), Some("aider"), None, &state_of).is_none(), "a screen-only agent is no Thread's, even if it was noted");
        assert!(agent_for_new_thread(&entries, config.default_chat_agent.as_deref(), None, None, &state_of).is_none(), "and with none that can be started there is none");
        assert!(agent_for_new_thread(&[], config.default_chat_agent.as_deref(), Some("codex"), None, &state_of).is_none(), "an empty catalogue has none");
    }

    #[test]
    fn the_card_that_says_an_agent_is_not_signed_in_does_not_hold_its_thread_at_work() {
        let asking = heard(vec![sign_in_card(1)]);
        assert!(chat_is_working(&asking) && !is_at_work(&asking), "a question stands there with nobody at work behind it: the way out of the card is another agent");
        // What does hold a Thread at work stays so: a turn that goes on, and a question of the agent's own.
        assert!(is_at_work(&heard(vec![chat::Event::Started])), "a turn that goes on");
        let question = chat::Event::Ask {
            id: 3,
            what: chat::AskKind::Question,
            title: "Which branch?".into(),
            details: Vec::new(),
            offers: vec!["main".into()],
            shape: chat::Shape::default(),
        };
        assert!(is_at_work(&heard(vec![chat::Event::Started, question])), "a question of the agent's own");
    }

    // His A916a: the card that asks to sign in offers every agent that is ready and not the first alone, and a Thread with none is told an empty list, not nothing.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_window_tells_every_agent_that_is_ready_with_the_one_used_last_first(cx: &mut TestAppContext) {
        use super::super::limit_continue_window_tests::{at_its_limit, no_accounts, PANE};
        let _store = no_accounts("switch-ready-list");
        let here = crate::testkit::PROGRAM_HERE;
        let scene = at_its_limit(cx, "switch-ready-list", "Claude Code", &[("Claude Code", here), ("Codex", here), ("Gemini CLI", here)], false, false);
        let ids = |cx: &mut TestAppContext| {
            cx.update(|cx| scene.ws.read(cx).continue_choice_for(PANE, cx)).map(|next| next.ready.into_iter().map(|ready| (ready.id, ready.name)).collect::<Vec<_>>())
        };
        let pair = |id: &str, name: &str| (id.to_string(), name.to_string());
        assert_eq!(ids(cx), Some(vec![pair("codex", "Codex"), pair("gemini-cli", "Gemini CLI")]), "both that are here, in the order of the cards where none was used, and never the agent that asks");
        // The window noted that Gemini was the agent used last in some project.
        cx.update(|cx| scene.ws.update(cx, |ws, _| assert!(ws.projects.agents.note(Path::new("/projects/alpha"), "gemini-cli"))));
        assert_eq!(ids(cx), Some(vec![pair("gemini-cli", "Gemini CLI"), pair("codex", "Codex")]), "the one used last is first");
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn where_no_agent_is_ready_the_window_tells_an_empty_list_and_not_nothing(cx: &mut TestAppContext) {
        use super::super::limit_continue_window_tests::{at_its_limit, no_accounts, NOT_HERE, PANE};
        let _store = no_accounts("switch-ready-none");
        let scene = at_its_limit(cx, "switch-ready-none", "Claude Code", &[("Claude Code", crate::testkit::PROGRAM_HERE), ("Gemini CLI", NOT_HERE)], false, false);
        let next = cx.update(|cx| scene.ws.read(cx).continue_choice_for(PANE, cx)).expect("a Thread of this computer can be switched");
        assert!(next.ready.is_empty(), "the other agent is not here: {next:?}");
        assert!(!next.lifted, "no limit was told of");
    }
}
