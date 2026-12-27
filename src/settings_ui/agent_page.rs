//! The page of Settings, Agents (`agent_page`), in four tabs (`tabs`, `agent_card::Tab`): Connections, which is the page that opens with the window (one list of the agents, each with the one word that says
//! how it stands, and what holds for all of them, shown once), the card of the selected agent, Thread, and Workers & access. One agent stays selected across the four. Each agent of the list opens the CARD of ONE agent, which holds what a person asks about it in the order they ask it (`agent_card::order`):
//! its head (its mark, its name, its version and where it was found, how it stands in one word and, only where the agent cannot be used as it is, the ONE button that mends that) with what fixes a failed check
//! under it; who it is signed in as (`accounts_part`: the sign-in, every account with `Sign in again` and `Sign out`, `Add account`, the rotation); what its plan has left (`plan_part`: the windows it told, as the
//! tab list and the field of a Thread draw them); how it opens and starts (a Thread or the Terminal, the model, the effort, the mode); how Cursio stands in it (`Set up` and `Take out`); and behind a fold of its
//! own, More, what is rarely changed. It is the one place of an agent: the Accounts page and the page of the plans are gone (a door that opened one of them opens this page), the card that opened under a row
//! of the old list is gone, and so is the sheet that the Thread opened over itself: the doors of the Thread open this page (`show_agent`).
//! A setting is shown once, where it applies: a row that holds for every agent is on one of the three tabs that are not the card of an agent, and on no other. Nothing of the page stands outside the scroller: its head, its list and its frames
//! are items of the shell's body, in the column that every page has (`calm::PAGE_MOST`), and they take no width of their own.
//!
//! Nothing here reads a file on the window's thread but the one that a press has just written (`starts`): what the frames say is `agent_page::Data`, put together out of the way of
//! the window when the page is opened and when an agent is picked. The page writes nothing of an agent's own files but the few keys that a card marks as written (the four of Codex's settings
//! file that Cursio always wrote, Cursor Agent's Vim keys and thinking, pi's theme and hiding of thinking) and a rule that a press on `Remove` takes out of a permissions list of Cursor
//! Agent's file, by the press of a person and through the one writer of the settings sheet (`starts`); every other value of the rows of how it starts is a word of Cursio's own table that a
//! start gives the agent. How an agent stands is said in the six words of `welcome::stand` alone, and each button does what it always did (`catalogue_sign_in`, `catalogue_run`,
//! `catalogue_check`, the card's own line typed into a new tab).
//!
//! The frames that are always open are one function each (`frame_accounts`, `frame_plan`, `frame_starts`, `frame_cursio`), and the fold More is five groups in the same order on every agent (`more`: how Cursio uses the
//! agent, what it has, what it may do without asking, its files, its program and models), each made by the file that knows its facts: what one of them shows can change without touching the others.

use super::rows::Step;
use super::*;
use crate::agent_page::{after_a_colon, Data, Hears, Known, Source};
use crate::agent_sheet::FileState;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;
use crate::agent_page::setup::{self, Retry};
use crate::design::{Form, Lit, Shaped};

// The four tabs: the row of them, what Connections, Thread and Workers & access draw, the door of a card to Customize, how a tab is gone to, and the table of what a search finds on each.
#[path = "agent_page/tabs.rs"]
pub(in crate::settings_ui) mod tabs;

// The rows Model, Effort and Mode of the frame `How it starts`: what a Thread of the agent is started with, and where a pick of each is written.
#[path = "agent_page/starts.rs"]
mod starts;

// The frame `Cursio in <Agent>` (its hooks and skill, what is wrong with how it stands, how it opens) and the first group behind the fold, `How Cursio uses it` (the status, the level of
// Cursio's tools for the agent, what a helper may do, its place in the `+` menu, the model for small jobs and the accounts), with the menu of the account for the head.
#[path = "agent_page/cursio.rs"]
mod cursio;

// The group `What it has`: a row for each kind that the agent has, with the names and the count, and a press to Customize on that kind.
#[path = "agent_page/has.rs"]
mod has;

// The rows of the program and of the models (`Program and flags`, `Model id`, `Models in the list`), which stand in the last group of the fold, and the fields of the page that take a typed word.
#[path = "agent_page/texts.rs"]
pub(in crate::settings_ui) mod texts;

// The frame `Allowed`: what the agent's own rules let it do without asking, and what Cursio was told to allow for the Thread in front, each of which can be forgotten.
#[path = "agent_page/allowed.rs"]
pub(in crate::settings_ui) mod allowed;

// The rows of the keys of the agent's own settings file that a press changes besides the rows of a start (Cursor Agent's Vim keys and thinking, pi's theme and hiding of thinking), which stand
// in the group `Files` of the fold.
#[path = "agent_page/key_rows.rs"]
mod key_rows;

// The part `Accounts` of the card: the sign-in, every account with what can be done to it, the door that adds one and the switch of the rotation.
#[path = "agent_page/accounts_part.rs"]
mod accounts_part;

// The part `Usage and limits` of the card: the windows the agent told, or what stands in the way, or the door to its own screen.
#[path = "agent_page/plan_part.rs"]
mod plan_part;

// The page for every agent: what holds for all of them, shown once, under the list of the agents.
#[path = "agent_page/everyone.rs"]
pub(in crate::settings_ui) mod everyone;

// The list of the agents at the top of that page: a line for each with ONE word of how it stands and, where it is not ready, ONE button.
#[path = "agent_page/list.rs"]
pub(in crate::settings_ui) mod list;

/// What the first sentence of the door `Sign in` says (`agent_page_sign_in_first`): that the agent is signed in, that it is not, or that Cursio cannot see it. The word of the probe and of the dump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignInSaid {
    Signed,
    NotSigned,
    Unseen,
}

/// Where the page of an agent that is here says whether it is signed in (`agent_page_sign_in_place`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum SignInPlace {
    /// The agent needs a sign-in: the line of the part `Accounts`, whose sentence says where Sign in goes (the head has the button).
    Top,
    /// The agent has an account and Cursio says whether it is signed in, or that it cannot see: one quiet line in the part `Accounts` (`accounts_part`).
    Fold(SignInSaid, String),
    /// Nothing is said: an agent that takes the person's own provider keys and has not said that it needs a sign-in, or one whose command has not answered yet.
    Nowhere,
}

impl SignInSaid {
    fn probe(self) -> &'static str {
        match self {
            SignInSaid::Signed => "agent-page-says-signed",
            SignInSaid::NotSigned => "agent-page-says-not-signed",
            SignInSaid::Unseen => "agent-page-says-unseen",
        }
    }

    fn dump(self) -> &'static str {
        match self {
            SignInSaid::Signed => "signed",
            SignInSaid::NotSigned => "not-signed",
            SignInSaid::Unseen => "unseen",
        }
    }
}

// The fold `More`: its groups and the one shape of its rows.
#[path = "agent_page/more.rs"]
mod more;

/// How tall the head of the agent is at the least: it is as tall as its lines need where they are more than one line of the word, one line of the place and the mark.
pub(in crate::settings_ui) const HEAD_HEIGHT: f32 = 56.0;
/// How wide the column of the page is at the most on the sheet of Customize: what the widest card leaves (the card, less the list of pages and the room of the page at both sides). The head and the
/// frames stand in it there and take what the card gives them up to this, and under it where the sheet has less. In the window the shell's column (`calm::PAGE_MOST`) is narrower and is the one that holds.
pub(in crate::settings_ui) const COLUMN_MOST: f32 = super::MOST_ACROSS - super::SIDEBAR - 2.0 * controls::XL;
/// The least that Rex Beta's settings window gives the page beside its list of pages (480, the width its detail pane is never made smaller than): the column of the page
/// asks for it where the card can give it.
#[cfg(test)]
pub(in crate::settings_ui) const COLUMN_LEAST: f32 = 480.0;
// What a search lists of the page of an agent, each by its label and its words. The table of the search (`searchable_plan`) and the page read them from here, and the page draws a
// frame with nothing in it until it has read the agent's files (`agent_page_no_lines`), so a search finds a frame at once and takes the person to it where the page has it.
pub(in crate::settings_ui) use accounts_part::FRAME_ACCOUNTS;
pub(in crate::settings_ui) use plan_part::FRAME_PLAN;
pub(in crate::settings_ui) const FRAME_STARTS: (&str, &str) = (tr_const!("How it starts"), "starts model effort mode opens thread terminal tab tile palette");
pub(in crate::settings_ui) const FRAME_CURSIO: (&str, &str) = (CURSIO_IN, "cursio hooks skill set up take out thinking summaries");
// The groups of the fold of the page, More, in the order they are drawn: how Cursio uses the agent, what it has, what it may do without asking, its files, and its program and models. They are listed
// by a search as the frames that were always the rest of the page are.
pub(in crate::settings_ui) const FRAME_TOOLS: (&str, &str) =
    (tr_const!("How Cursio uses it"), "cursio status tools worker helper power level menu place order small jobs model plus");
pub(in crate::settings_ui) const FRAME_HAS: (&str, &str) = (tr_const!("What it has"), "has skills servers rules commands hooks subagents plugins add");
pub(in crate::settings_ui) use allowed::FRAME_ALLOWED;
pub(in crate::settings_ui) const FRAME_FILES: (&str, &str) = (tr_const!("Files"), "settings file open sessions earlier history project resume kept");
pub(in crate::settings_ui) const FRAME_PROGRAM: (&str, &str) = (
    tr_const!("Program and models"),
    "program flags model id models list typed usage limits stats homepage command run runs show hide about computers another computer",
);

/// The head over how to get an agent that is not here: a row of the table with the hole `{name}`, kept in a constant so that its English can be filled in by hand (`diagnostics_page::kept_told`).
const GET_IT: &str = tr_const!("Get {name}");
/// The mark of an agent in the head.
const HEAD_MARK: f32 = 36.0;
/// How wide the words of the head are asked to be before the account and the button go under them: the name, how the agent stands and where it is, side by side with the account's menu
/// where the column has room for both and one over the other where it has not.
const WORDS_ASKED: f32 = 160.0;

/// What the page of an agent remembers between frames.
#[derive(Default)]
pub(in crate::settings_ui) struct AgentPage {
    /// The tab that stands: Connections is what opens with the window. A tab that cannot be drawn (the card of an agent while none is listed) is drawn as Connections (`agent_tab_shown`).
    tab: agent_card::Tab,
    /// The agent that is selected: the one whose card the tab Agent settings draws, and the one that stays selected while another tab stands, so that going to Thread and back never loses it. None until one is
    /// picked, and then the tab Agent settings takes the first that is here (`agent_to_show`).
    picked: Option<VendorId>,
    /// The agent whose page was shown last: where a search for a setting of one agent goes while another tab stands (`agent_page_for_row`), and none until one was.
    last: Option<VendorId>,
    /// What was read for the page of this agent, out of the way of the window.
    read: Option<(VendorId, Data)>,
    /// What the last press on a key of the agent's own file did, for each key (by its id in the card), so that its row says it and Undo has what to put back.
    said: Vec<(&'static str, starts::Said)>,
    /// The Thread that Settings was opened from: its agent and the chips it holds, so that the rows of that agent say what the Thread uses. What a Thread that runs holds is what
    /// it began with, so this is taken when the window opens and again when a door of a Thread asks for the page of its agent (`Shell::open_agent_settings`), never while the page is open.
    thread: Option<(VendorId, Vec<crate::chat::Setting>)>,
    pub(in crate::settings_ui) profile: Option<(VendorId, String)>,
    /// Whether the agents that are not installed are listed (`list`): they are folded behind one line while some agent is here, and a person who looks for one opens it.
    missing_shown: bool,
    _task: Option<Task<()>>,
    /// How many rows the page of the picked agent drew in the two frames that are always open (how it starts, how Cursio stands in it) at the last draw: the rule of the page is six at the most.
    #[cfg(test)]
    rows_own: std::cell::Cell<usize>,
    /// A test's own home and project, so that the read is made at once, on the window's thread, from files that the test made.
    #[cfg(all(test, feature = "offscreen"))]
    source: Option<Source>,
}

impl AgentPage {
    /// The agent whose card is shown: the selected one while the tab Agent settings stands, none while another tab does.
    pub(in crate::settings_ui) fn picked_vendor(&self) -> Option<VendorId> {
        self.picked.filter(|_| self.tab == agent_card::Tab::Agent)
    }

    /// The agent that is selected, whichever tab stands.
    pub(in crate::settings_ui) fn selected_vendor(&self) -> Option<VendorId> {
        self.picked
    }

    /// The tab that was asked for.
    pub(in crate::settings_ui) fn tab(&self) -> agent_card::Tab {
        self.tab
    }
}

/// One agent of the list, as the page has it now.
struct Listed<'a> {
    agent: welcome::Agent,
    entry: &'a Entry,
    state: State,
    line: Line,
    /// How omp's optional context extension stands (`agents_page::context`): read for omp alone, where the rows are made, as the line's own facts are.
    breakdown: Option<agents_page::context::Breakdown>,
}

impl SettingsView {
    /// Whether the card of an agent is what the body of the window shows now: the tab Agent settings, not in a search, and not on the sheet of Customize.
    pub(in crate::settings_ui) fn agent_page_shown(&self, searching: bool) -> bool {
        self.page == Page::Agents && !self.sheet && !searching && self.catalogue.agent_page.tab == agent_card::Tab::Agent
    }

    /// The agents of the first screen (one for every card there is), in its order, each with the entry of the catalogue that stands for it: the ones that are not installed are listed too,
    /// for each has a page of its own. An agent that the catalogue has no entry for has no row, and neither has Cursor Agent where its program is Grok Build's too
    /// (`catalogue::is_folded`: one program is listed once).
    fn agent_page_lines(&self) -> Vec<Listed<'_>> {
        let places = self.setup_places();
        welcome::Agent::all()
            .iter()
            .copied()
            .filter_map(|agent| {
                let entry = self.catalogue_entries().iter().find(|entry| !entry.own && agents_page::follows(entry) == Some(agent))?;
                if crate::catalogue::is_folded(entry) {
                    return None;
                }
                let state = self.catalogue_state(&entry.id);
                let line = self.line_for(entry, &state, self.catalogue_busy(&entry.id), &places);
                let breakdown = (agent == welcome::Agent::Omp).then(|| agents_page::context::Breakdown::read(&places));
                Some(Listed { agent, entry, state, line, breakdown })
            })
            .collect()
    }

    /// Where the agent whose page is drawn stands in the list: the one that was picked. None is the page for every agent, which stands while no agent is picked and where the picked one is
    /// not listed.
    fn agent_page_at(&self, lines: &[Listed<'_>]) -> Option<usize> {
        let picked = self.catalogue.agent_page.picked;
        lines.iter().position(|row| Some(row.agent.id()) == picked)
    }

    fn default_program(&self, agent: welcome::Agent) -> bool {
        setup::uses_default(self.config.program_of(agent.spec().key), |line| crate::catalogue::program_words(line).is_ok())
    }

    /// What the window knows of how this agent stands that no file says: what its row knows. The head asks for a step of Cursio's hooks only where the list does (`agents_page::listed_setup`):
    /// where the agent is used in a Terminal tab. An agent that opens as a Thread is as ready as it is, and the line `Hooks and skill` of its page has the step for whoever wants it.
    fn agent_page_known(&self, row: &Listed<'_>) -> Known {
        Known {
            state: row.state.clone(),
            step_left: matches!(agents_page::listed_setup(row.entry, &row.line), agents_page::Setup::Off | agents_page::Setup::Part(_)),
            known_bad: self.default_program(row.agent) && self.update_for_bad(row.entry),
        }
    }

    /// What the look at the computer found of this agent, with what the page knows laid over it: none until the first look is back.
    fn agent_page_found(&self, row: &Listed<'_>, stand: Stand) -> Option<crate::agents_health::Found> {
        let read = self.catalogue.health.get(&row.agent.id())?;
        let said = self.catalogue.checked.get(&row.entry.id).and_then(|checked| checked.reply.as_ref());
        let mut found = health::found_for(read, &row.state, said, self.agent_newer(row.entry, stand));
        // A stored credential may belong to another executable or have expired.
        if !matches!(row.state, State::Ready | State::NeedsSignIn)
            && (said.is_some() || !self.agent_signed_in_by_files(row.agent))
        {
            found.signed_in = None;
        }
        if !self.default_program(row.agent) {
            found.place = None;
            found.version = None;
            found.update = None;
        }
        // A program that could not be run when it was asked its version says why in the line under the head (`Installed` is then not `Ok`, `agents_health::installed`).
        Some(crate::agents_health::Found { broken: self.catalogue_run_failed(&row.entry.id), ..found })
    }

    /// What the read of the picked agent is given, taken before the read goes out of the way of the window.
    fn agent_page_inputs(&self) -> Option<(VendorId, Known, crate::agents_health::Found)> {
        let lines = self.agent_page_lines();
        let row = &lines[self.agent_page_at(&lines)?];
        let known = self.agent_page_known(row);
        let found = self.agent_page_found(row, known.stand())?;
        Some((row.agent.id(), known, found))
    }

    /// Where the files are read from: this person's own, for the project of the front tab (their home where no tab has one), or a test's own.
    fn agent_page_source(&self) -> Source {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(source) = &self.catalogue.agent_page.source {
            return source.clone();
        }
        Source::here(self.front.as_ref().map(|front| front.root.clone()).unwrap_or_else(crate::os_paths::home_dir))
    }

    /// Reads what the page of the picked agent says, out of the way of the window (files and folders only: no agent is run). The page opens, an agent is picked and
    /// the look at the computer comes back: each asks again, and what was asked before is let go. A test starts nothing out of the way: its read is made at once
    /// where it says (`agent_page_in`).
    pub(in crate::settings_ui) fn agent_page_ask(&mut self, cx: &mut Context<Self>) {
        let Some((vendor, known, found)) = self.agent_page_inputs() else { return };
        let source = self.agent_page_source();
        #[cfg(all(test, feature = "offscreen"))]
        if self.catalogue.agent_page.source.is_some() {
            let data = Data::read(vendor, &known, &found, &source);
            self.agent_page_got(vendor, data, cx);
            return;
        }
        if cfg!(test) {
            return;
        }
        self.catalogue.agent_page._task = Some(cx.spawn(async move |this, cx| {
            let data = cx.background_executor().spawn(async move { Data::read(vendor, &known, &found, &source) }).await;
            let _ = this.update(cx, |this, cx| this.agent_page_got(vendor, data, cx));
        }));
    }

    /// What the read of an agent brought, put in the page. The first words of an agent fill the frames that were blocks of no height (`agent_page_no_lines`), and a row of the page
    /// that a search went to, which stands under them, is taken down by all of their height after the page was taken to it: the page is taken to the row again (`lit_row_moved`).
    fn agent_page_got(&mut self, vendor: VendorId, data: Data, cx: &mut Context<Self>) {
        let first = self.catalogue.agent_page.read.as_ref().is_none_or(|(had, _)| *had != vendor);
        self.catalogue.agent_page.read = Some((vendor, data));
        if first {
            self.lit_row_moved(Page::Agents);
        }
        cx.notify();
    }

    /// A test's page that has no home of its own any more, as it is while the files of an agent are being read: what is asked for is not answered until `agent_page_in` tells it again.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn agent_page_read_pending(&mut self) {
        self.catalogue.agent_page.source = None;
    }

    /// A test's page, told where the files are and the project: the page of the picked agent is read from there at once.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn agent_page_in(&mut self, source: Source, cx: &mut Context<Self>) {
        self.catalogue.agent_page.source = Some(source);
        self.agent_page_ask(cx);
    }

    /// A press on a line of the list: the card of that agent, from its top.
    fn agent_page_pick(&mut self, agent: welcome::Agent, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_show(agent_card::Tab::Agent, Some(agent.id()), window, cx);
    }

    /// A press on the way back from the card of an agent: the list of the agents, from its top. The agent stays selected.
    pub(in crate::settings_ui) fn agent_page_pick_everyone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_show(agent_card::Tab::Connections, None, window, cx);
    }

    /// A test's page of the first agent of the list: most of the tests are about the page of one agent, and the window opens on the list.
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_page_pick_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = self.agent_page_lines().first().map(|row| row.agent.id()) {
            self.agent_page_show(agent_card::Tab::Agent, Some(first), window, cx);
        }
    }

    pub(crate) fn agent_page_profile(&mut self, profile: Option<(VendorId, String)>, cx: &mut Context<Self>) {
        self.catalogue.agent_page.profile = profile;
        cx.notify();
    }

    /// The page of one agent, asked for by a door of a Thread or of the agent's own screen (`Shell::open_agent_settings`): Agents, with this agent picked and its page from the top. Unlike
    /// a press on a row of the list it reads the agent's files again where that agent was picked already: the person may have changed a file since, and the door is a new look. The
    /// keyboard comes to the settings, as it does for the doors of the other pages. The Thread that the door was pressed in is told apart (`agent_page_thread`).
    pub fn show_agent(&mut self, vendor: VendorId, window: &mut Window, cx: &mut Context<Self>) {
        self.catalogue.agent_page.profile = None;
        self.go(Page::Agents, window, cx);
        // The same as a press on a row of the list: what a search lit is left behind (`lit_row_moved`), and the read is asked again where the agent was the one already.
        self.agent_page_go(agent_card::Tab::Agent, Some(vendor), true, window, cx);
        self.take_keyboard(window, cx);
    }

    /// The fold of an agent's page as a page begins: shut, as a person finds it for an agent that has nothing of its own behind it, and open for one that has. What a person set is never behind a line
    /// they have to find (the rule of the fold of the page for every agent, `advanced_set`).
    fn agent_more_shows_what_is_set(&mut self, vendor: Option<VendorId>) {
        self.expanded_advanced.remove(ADVANCED_AGENT);
        self.expanded_advanced.remove(ADVANCED_AGENT_MODELS);
        self.expanded_advanced.remove(ADVANCED_AGENT_PROGRAM);
        self.expanded_advanced.remove(ADVANCED_AGENT_RULES);
        if vendor.is_some_and(|vendor| self.agent_more_is_set(vendor)) {
            self.expanded_advanced.insert(ADVANCED_AGENT);
        }
        // The models that the lists leave out are what the person set in the fold of the models, so that fold is open for them (a model id that is typed is said by the row `Model` above the fold).
        if vendor.is_some_and(|vendor| !self.config.hidden_of(vendor.spec().key).is_empty()) {
            self.expanded_advanced.insert(ADVANCED_AGENT_MODELS);
        }
        // The line that starts the agent, where one is saved, is what the person set in the fold of the program.
        if vendor.is_some_and(|vendor| self.config.program_of(vendor.spec().key).is_some()) {
            self.expanded_advanced.insert(ADVANCED_AGENT_PROGRAM);
        }
    }

    /// Whether a row behind the fold of this agent's page is not as it starts: a level of Cursio's tools for it alone, a program of its own, models left out of its lists, a model for its small jobs,
    /// or the agent left out of the `+` menu. The rows of what it has and may do and of its sessions are facts that the page reads and have no state of the person's to find.
    fn agent_more_is_set(&self, vendor: VendorId) -> bool {
        let (config, key) = (&self.config, vendor.spec().key);
        let left_out_of_menu = self.agent_page_lines().iter().any(|row| row.agent.id() == vendor && config.agent_menu.is_hidden(&row.entry.id));
        config.agent_start_of(vendor).is_some_and(|start| start.tools.is_some())
            || config.program_of(key).is_some()
            || config.small_job_model_of(key).is_some()
            || !config.hidden_of(key).is_empty()
            || left_out_of_menu
    }

    /// Whether the tab that stands is Connections: the list of the agents and what holds for all of them, which is what stands while the window opens.
    pub(in crate::settings_ui) fn agent_page_for_all(&self) -> bool {
        self.catalogue.agent_page.tab == agent_card::Tab::Connections
    }

    /// The tab that holds the row that a search, a pointer or a door of the palette goes to, once Agents is open, and the agent whose card holds it. A frame of the card of an agent takes the card of the agent
    /// that stays selected where it fits (else the one shown last, else the first of the list), with More of that card open where the frame stands behind it; every other row is on the tab that the table of the
    /// search says (`agent_tab_of`), and the agent stays selected there. The row that is lit is then on the tab that stands.
    pub(in crate::settings_ui) fn agent_page_for_row(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let is_frame = |frames: &[(&'static str, &'static str)]| frames.iter().any(|(label, _)| tr!(*label) == title);
        // One of the three settings of the plans, where they stand in the plan part of the cards: it is on the card of an agent that has that part, so a card that has none is left for one that has.
        use crate::settings_ui::subscriptions_page::{IN_LIST, SHOW_LEFT, TASK_BUDGET};
        let plan_setting = [SHOW_LEFT, IN_LIST, TASK_BUDGET].iter().any(|own| tr!(*own) == title) && self.plan_settings_on_cards();
        let customize_door = tr!(tabs::CUSTOMIZE_AGENT) == title;
        if is_frame(&everyone::AGENT_FRAMES) || plan_setting || customize_door {
            let fits = |this: &Self, vendor: VendorId| !plan_setting || this.agent_tells_plan(vendor);
            let selected = self.catalogue.agent_page.picked.filter(|picked| fits(self, *picked));
            let to = selected.or_else(|| {
                let lines = self.agent_page_lines();
                let thread = self.catalogue.agent_page.thread.as_ref().map(|(vendor, _)| *vendor);
                // The Thread in front names the agent that the plans' door goes to; for a frame the agent shown last comes first.
                let asked = if plan_setting { thread.or(self.catalogue.agent_page.last) } else { self.catalogue.agent_page.last.or(thread) };
                let last = asked.filter(|last| lines.iter().any(|row| row.agent.id() == *last && (!plan_setting || self.card_tells_plan(row))));
                // A setting of the plans goes to the first agent that has a plan part where the one asked for has none.
                let with_plan = lines.iter().find(|row| plan_setting && self.card_tells_plan(row)).map(|row| row.agent.id());
                // Before the list of agents is in, the first of the first screen is the one: the door cannot wait for the list.
                last.or(with_plan).or_else(|| lines.first().map(|row| row.agent.id())).or_else(|| welcome::Agent::all().first().map(|agent| agent.id()))
            });
            self.agent_page_show(agent_card::Tab::Agent, to, window, cx);
            if is_frame(&everyone::AGENT_FRAMES_IN_MORE) {
                self.expanded_advanced.insert(ADVANCED_AGENT);
            }
        } else {
            let tab = self.agent_tab_of(title).unwrap_or(agent_card::Tab::Connections);
            self.agent_page_show(tab, None, window, cx);
        }
    }

    /// How many rows the page of the picked agent drew in its two frames that are always open, at the last draw, for a test.
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_page_rows_own(&self) -> usize {
        self.catalogue.agent_page.rows_own.get()
    }

    /// The agent whose card is shown (none while another tab stands), and the agent of the Thread that the settings were opened from, for a test.
    #[cfg(test)]
    pub fn agent_page_picked(&self) -> (Option<VendorId>, Option<VendorId>) {
        (self.catalogue.agent_page.picked_vendor(), self.catalogue.agent_page.thread.as_ref().map(|(vendor, _)| *vendor))
    }

    /// The agent that is selected, whichever tab stands, and the tab, for a test.
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_page_selected(&self) -> (Option<VendorId>, agent_card::Tab) {
        (self.catalogue.agent_page.selected_vendor(), self.catalogue.agent_page.tab())
    }

    /// What was read for the page of this agent: none until the read is back, and none of another agent's.
    fn agent_page_data(&self, agent: welcome::Agent) -> Option<&Data> {
        self.catalogue.agent_page.read.as_ref().filter(|(vendor, _)| *vendor == agent.id()).map(|(_, data)| data)
    }

    // ---- the head -------------------------------------------------------------------------------

    /// The head of the agent, the first thing of its page: the way back to the list of the agents, then 56 points at the least and as tall as its lines, with its mark, its name and how it stands
    /// in one word, under them where it is and what version, and at the right the ONE button, only where the agent cannot be used as it is.
    fn agent_page_head(&self, row: &Listed<'_>, stand: Stand, working: Option<&'static str>, step: Option<Step>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = row.agent;
        let program = self.agent_page_data(agent).filter(|_| self.default_program(agent)).and_then(|data| data.program.as_ref());
        let found = program.and_then(|program| match (&program.version, &program.place) {
            (Some(version), Some(place)) => Some(format!("{version} \u{b7} {place}")),
            (Some(only), None) | (None, Some(only)) => Some(only.clone()),
            (None, None) => None,
        });
        let action = step.and_then(|step| self.agent_page_action(&row.entry.id, step, cx));
        let word_says = list::head_says_word(stand, working, action.is_some());
        let words = div().flex_grow(1.0).flex_shrink(1.0).flex_basis(px(WORDS_ASKED)).min_w_0().child(
            // The name is the one thing of the head that never gives way. The word of how it stands is beside it where the room of the column has both, and under it where it has not (the
            // button takes its share first, and the word beside the name cut it to `Clau…`); a word that needs three lines takes them and the head grows by them.
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(controls::SM))
                .text_size(px(13.5))
                .line_height(px(17.0))
                .child(named(
                    div().max_w_full().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(agent.title())),
                    || "agent-page-name".to_string(),
                ))
                .children(word_says.then(|| {
                    let word = self.agent_page_word(row, stand, working);
                    let mut said = div().id("agent-page-word").max_w_full().min_w_0().text_color(rows::tone_of(stand, working.is_some(), &theme)).child(word.clone());
                    // The sentence that the tip on the same word has in the list of the agents, so that the two never say it differently.
                    if let Some(meaning) = list::stand_meaning(stand, working, self.agent_signed_in_by_files(agent)) {
                        said.interactivity().tooltip(widgets::tip_with(word.to_string(), meaning.to_string(), theme));
                    }
                    named(said, || "agent-page-word".to_string())
                })),
        );
        // The words and the button are ONE flow that wraps: where the column has not the room for both side by side the button goes under the words, so that the sentence of what to do
        // (`Cursio cannot hear it yet`) is never cut. Nothing is cut with an ellipsis: the words take the lines they need and the head is as tall as they are. The account in use is not
        // here: its menu stands beside the title of the part `Accounts` (`frame_accounts`).
        let flow = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(controls::MD))
            .gap_y(px(controls::SM))
            .child(words)
            .children(action.map(|button| div().flex_none().child(button)));
        // Where the program is and what version stands UNDER the whole flow, so that it has the width of the column and not what the button leaves of it: it wraps, it is not cut.
        let right = div().flex_1().min_w_0().flex().flex_col().child(flow).when_some(found, |column, found| {
            column.child(named(
                div().min_w_0().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(found)),
                || "agent-page-where".to_string(),
            ))
        });
        named(
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .child(self.agent_page_back(cx))
                .child(
                    div().w_full().min_h(px(HEAD_HEIGHT)).py(px(controls::XS)).px(px(controls::MD)).flex().items_center().child(named(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(controls::MD))
                            .child(crate::welcome_ui::agent_tile(theme, agent.title(), HEAD_MARK, Some(stand)))
                            .child(right),
                        || "agent-page-column".to_string(),
                    )),
                ),
            || "agent-page-head".to_string(),
        )
        .into_any_element()
    }

    /// The way back from the card of an agent to the list of them, the tab Connections: a quiet line over the head, the chevron and the tab's name. The agent stays selected. The
    /// Escape key of the window goes back one page, as it does on every page.
    fn agent_page_back(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .id("agent-page-back")
                .flex_none()
                .self_start()
                .h(px(28.0))
                .px(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::XS))
                .shaped(Form::Control)
                .cursor_pointer()
                .lit_shaped(&theme, Lit::Chip)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.agent_page_pick_everyone(window, cx)))
                .text_size(px(calm::NAME_SIZE))
                .text_color(theme.text_dim)
                .child(glyph(assets::CHEVRON_LEFT, controls::ICON, theme.text_dim))
                .child(agent_card::Tab::Connections.title()),
            || "agent-page-back".to_string(),
        )
        .into_any_element()
    }

    /// The one button of the head, for the step that the row would have: Sign in and Install and Check and Update, and Set up where the head's own words are that step (`Cursio cannot hear it
    /// yet`): the words and their door stand in one line, and the line `Hooks and skill` of the frame of Cursio's part does not draw a second one (`head_carries_set_up`, b5340).
    fn agent_page_action(&self, id: &str, step: Step, cx: &mut Context<Self>) -> Option<AnyElement> {
        let label = match step {
            Step::SetUp(agent) => return Some(self.cursio_set_up_button(agent, cx)),
            Step::SignIn | Step::OpenInTab => Stand::SignIn.action(),
            Step::Install => Stand::NotInstalled.action(),
            Step::Check => Stand::Failed.action(),
            Step::Update(_) => Stand::Update.action(),
        }?;
        // The name is made of the English of the label (`i18n::source`): in a Russian window the label is another word.
        let (id, name) = (id.to_string(), format!("agent-page-action-{}", probe::slug(crate::i18n::source(label), || "step".to_string())));
        let button = widgets::button(SharedString::from(name.clone()), label, Kind::Secondary, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match step {
            Step::SignIn => this.catalogue_sign_in(&id, cx),
            Step::OpenInTab => this.catalogue_start(&id, cx),
            // The first line of how to get it is typed into a new tab and not run: Return is the person's.
            Step::Install => this.catalogue_run(&id, 0, cx),
            Step::Check => this.catalogue_check(&id, cx),
            Step::Update(line) => cx.emit(SettingsEvent::TypeInNewTab(line.to_string())),
            Step::SetUp(_) => {}
        }));
        Some(named(button, move || name).into_any_element())
    }

    // ---- the body -------------------------------------------------------------------------------

    /// What the body holds: what stands wrong with the catalogue and the tab that stands (the row of the four tabs is drawn over the body, `agents_tab_strip`). Connections is the list of the agents and what holds for all of them, Thread what holds
    /// for the Threads of every agent, Workers & access what agents may start and do (`tabs`). The card of an agent (`agent_tab_items`) is what is said first of how it stands, the frames of the rows that
    /// are its own (how it starts, how Cursio stands in it), and behind a fold of its own, More, what is rarely changed: its file and models, its tools from Cursio and its menu and accounts, what it has and
    /// may do, its sessions, and its homepage and command.
    pub(in crate::settings_ui) fn agent_page_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let lines = self.agent_page_lines();
        let tab = self.agent_tab_shown(&lines);
        let mut items: Vec<Item> = Vec::new();
        for problem in &self.catalogue.merged.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        match tab {
            agent_card::Tab::Connections => items.extend(self.connections_items(&lines, window, cx)),
            agent_card::Tab::Agent => items.extend(self.agent_tab_items(&lines, window, cx)),
            agent_card::Tab::Thread => items.extend(self.thread_items(cx)),
            agent_card::Tab::Workers => items.extend(self.workers_items(&lines, window, cx)),
        }
        items
    }

    /// The card of the selected agent, the tab Agent settings.
    fn agent_tab_items(&self, lines: &[Listed<'_>], window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        let Some(at) = self.agent_page_at(lines) else { return items };
        #[cfg(test)]
        self.catalogue.agent_page.rows_own.set(0);
        let row = &lines[at];
        let stand = self.run_stand(row.entry, self.agent_page_known(row).stand());
        let data = self.agent_page_data(row.agent);
        let working = self.row_working(row.entry, &row.line);
        let stock = self.default_program(row.agent);
        let setup = setup::setup(stand, row.entry.kind == crate::catalogue::Kind::Acp, !stock,
            stock && self.catalogue_incompatible(&row.entry.id), working.is_some());
        let step = self.row_step(row.entry, &row.line, stand, working.is_some())
            .or_else(|| (setup.retry == Some(Retry::Check)).then_some(Step::Check));
        // The head is the first thing of the page and goes up with it, as the head of every page does. It has no label: a search does not list it.
        items.push(Item::Block { label: "", #[cfg(test)] words: "", body: self.agent_page_head(row, stand, working, step, cx) });
        items.push(self.agent_tab_scope(row.agent));
        let retry = setup.retry.or_else(|| {
            let acp = row.entry.kind == crate::catalogue::Kind::Acp;
            let unsupported = !stock || row.agent.spec().first_screen.signed_in.command.is_none();
            let unknown = self.catalogue_status_of(&row.entry.id) == Some(None)
                || (acp && (unsupported || self.catalogue.checked.contains_key(&row.entry.id)));
            setup::retry_unknown(stand, acp, unknown, working.is_some())
        });
        if let Some(retry) = retry.filter(|_| !matches!(step, Some(Step::Check))) {
            let id = row.entry.id.clone();
            let button = widgets::button("agent-page-recheck", tr!("Check again"), Kind::Secondary, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    match retry {
                        Retry::Discover => this.catalogue_retry_discovery(&id, cx),
                        Retry::Check => this.catalogue_check(&id, cx),
                    }
                }));
            let body = named(div().px(px(controls::MD)).child(button), || "agent-page-recheck".to_string());
            items.push(Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() });
        }
        // What is behind the fold of the page: the groups of what is rarely changed, the same on every agent (`more`).
        let more: Vec<Item> = match stand {
            // Nothing of an agent that is not here is shown but how to get it, where its page is on the web and the program that runs it. That is three lines and no more, so there is no fold.
            Stand::NotInstalled => {
                items.push(self.agent_page_get(row, cx));
                items.push(self.agent_page_foot(row, window, cx));
                return items;
            }
            _ => {
                // The parts of the card, in the order of what a person asks about an agent (`agent_card::order`): how it stands and what fixes it, who it is signed in as, what its plan has left,
                // how it opens and starts, what of Cursio is in it, and behind a fold what is rarely changed. A part that has nothing to say is a line of no height, so that a search finds it at once.
                let mut kept = Vec::new();
                let mut has_model = false;
                for part in agent_card::order(true) {
                    match part {
                        agent_card::Part::State => {
                            items.extend(self.agent_page_failed_says(row, stand));
                            items.extend(self.agent_page_untried_says(row, stand));
                            if stock {
                                items.extend(self.agent_page_update_says(row, stand, cx));
                            }
                            if setup.program {
                                let field = self.agent_page_program_line(row, window, cx);
                                items.push(Item::Block { label: "", #[cfg(test)] words: "", body: field });
                            }
                        }
                        agent_card::Part::Accounts => items.push(self.frame_accounts(row, stand, window, cx).unwrap_or_else(|| self.agent_page_no_lines(FRAME_ACCOUNTS))),
                        agent_card::Part::Plan => match self.frame_plan(row, stand, cx) {
                            Some(frame) => {
                                items.push(frame);
                                items.extend(self.plan_setting_marks());
                            }
                            None => items.push(self.agent_page_no_lines(FRAME_PLAN)),
                        },
                        agent_card::Part::Starts => match data {
                            Some(data) => {
                                let (mut start, model) = self.agent_page_start_lines(row, data, cx);
                                has_model = model;
                                // How it opens, a Thread or the Terminal, is the first line of how it starts.
                                if let Some(opens) = self.cursio_opens_line(row, cx) {
                                    #[cfg(test)]
                                    self.catalogue.agent_page.rows_own.set(self.catalogue.agent_page.rows_own.get() + 1);
                                    start.insert(0, opens);
                                }
                                items.push(self.frame_starts(start).unwrap_or_else(|| self.agent_page_no_lines(FRAME_STARTS)));
                            }
                            None => items.push(self.agent_page_no_lines(FRAME_STARTS)),
                        },
                        agent_card::Part::Cursio => {
                            match data {
                                Some(_) => items.push(self.frame_cursio(row, cx).unwrap_or_else(|| self.agent_page_no_lines(FRAME_CURSIO))),
                                None => items.push(self.agent_page_no_lines(FRAME_CURSIO)),
                            }
                            // Skills, servers and rules of this agent are in reach from its card, not only from the list.
                            items.extend(self.agent_customize_door(row, cx));
                        }
                        agent_card::Part::More => kept = data.map_or_else(Self::agent_more_unread, |data| self.agent_more_items(row, data, has_model, window, cx)),
                        agent_card::Part::Get | agent_card::Part::Program => {}
                    }
                }
                kept
            }
        };
        items.push(self.calm_more(calm::MoreFold { id: ADVANCED_AGENT }, more, cx));
        items
    }

    /// A frame with nothing in it, as a block with no height: listed by its label and its words as the frame is, so that a search finds it at once, the table of the search says the same before the
    /// page has read the agent's files and after it, and an agent that has no row of a kind is not given an empty card.
    fn agent_page_no_lines(&self, (label, _words): (&'static str, &'static str)) -> Item {
        // `Within`, not an empty `Block`: a block takes the room that a section has over it whatever its height, and each frame with nothing in it was a band of blank page under the head.
        // Only while a search has just gone to the frame is it a block of no height, so that the light has a place to stand: a hit that lit nothing left the person with no sign of where it went.
        let title = tr!(label);
        if self.agent_page_gone_to(title) {
            Item::Block { label: title, #[cfg(test)] words: _words, body: div().into_any_element() }
        } else {
            Item::Within { title, #[cfg(test)] detail: String::new(), #[cfg(test)] words: _words }
        }
    }

    /// Whether the search went to the row called `title` of this page a moment ago (what `lit_at` asks of the row that it lights).
    fn agent_page_gone_to(&self, title: &str) -> bool {
        self.flash.as_ref().is_some_and(|flash| flash.page == self.page && flash.title == title)
    }

    /// A frame of a section: its name over a card of lines. The card is known to a script as `agent-page-frame-NAME`.
    fn agent_page_frame(&self, label: &'static str, words: &'static str, name: &'static str, lines: Vec<AnyElement>) -> Item {
        self.agent_page_frame_as(label.to_string(), label, words, name, lines)
    }

    /// The same under a heading that is not the label that Search finds the frame by: the name of the agent stands in it (`Cursio in Claude Code`).
    fn agent_page_frame_as(&self, heading: String, label: &'static str, words: &'static str, name: &'static str, lines: Vec<AnyElement>) -> Item {
        self.agent_page_frame_beside(heading, label, words, name, None, lines)
    }

    /// The same with a control at the right of the heading, on the line of the title and at the edge where the controls of the card's rows end (the account in use stands so, beside `Accounts`).
    fn agent_page_frame_beside(&self, heading: String, label: &'static str, _words: &'static str, name: &'static str, beside: Option<AnyElement>, lines: Vec<AnyElement>) -> Item {
        let theme = self.theme;
        let title = rhythm::group_label(heading, "", &theme);
        let head = match beside {
            Some(control) => div()
                .w_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(controls::MD))
                .child(div().flex_1().min_w_0().child(title))
                .child(div().flex_none().pr(px(controls::MD)).child(control))
                .into_any_element(),
            None => title.into_any_element(),
        };
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(head)
            .child(named(controls::settings_card(&theme).children(lines), move || format!("agent-page-frame-{name}")));
        Item::Block { label, #[cfg(test)] words: _words, body: body.into_any_element() }
    }

    /// The frame of how it starts: the rows of what a Thread of the agent is started with (Model, Effort, Mode) and the sentence of where a pick goes; for omp, the door to its own sheet. None for an
    /// agent that has none of these. The agent's file, its program and its models are behind the fold (`more`).
    fn frame_starts(&self, lines: Vec<AnyElement>) -> Option<Item> {
        (!lines.is_empty()).then(|| self.agent_page_frame(tr!(FRAME_STARTS.0), FRAME_STARTS.1, "starts", lines))
    }

    // ---- the states -----------------------------------------------------------------------------

    /// The line under the head of an agent that Check could not talk to: what the check came back with, in a line, and the one thing to do, which is the head's own `Check`. The reason is the
    /// catalogue's (`State::Failed`: it did not answer in so long, it would not start, it does not speak the protocol), cut at the end of its first line so that a program's whole output is
    /// never the page's. None for an agent that stands any other way, and for a program that could not even be run when it was asked its version: the line under the head says why already.
    fn agent_page_failed_says(&self, row: &Listed<'_>, stand: Stand) -> Option<Item> {
        let State::Failed(why) = &row.state else { return None };
        if stand != Stand::Failed || self.catalogue_run_failed(&row.entry.id).is_some() {
            return None;
        }
        let first = why.lines().next().unwrap_or_default().trim().trim_end_matches('.');
        let said = if first.is_empty() {
            tr_f!("Cursio could not talk to {name}. Press Check to try again.", name = row.agent.title())
        } else {
            tr_f!("Cursio could not talk to {name}: {why}. Press Check to try again.", name = row.agent.title(), why = crate::graphemes::head(first, 200))
        };
        let theme = self.theme;
        let body = named(
            div().w_full().max_w(px(COLUMN_MOST)).flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(said)),
            || "agent-page-says-failed".to_string(),
        );
        Some(Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() })
    }

    /// The one quiet line under the head of an agent that runs a version above the newest that its card was seen to work on (`NEWER_THAN_TESTED`): no fault, and no word of the list, for a person who meets
    /// an odd behaviour. None for any agent whose card has no range, whose version was not read, or that stands any way but here and in order (it is not signed in, it did not answer, it needs an update).
    fn agent_page_untried_says(&self, row: &Listed<'_>, stand: Stand) -> Option<Item> {
        if !matches!(stand, Stand::Ready | Stand::Found | Stand::OneStep) || !self.agent_newer_than_tested(row) {
            return None;
        }
        let theme = self.theme;
        let body = named(
            div().w_full().max_w(px(COLUMN_MOST)).flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(tr!(list::NEWER_THAN_TESTED))),
            || "agent-page-says-untried".to_string(),
        );
        Some(Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() })
    }

    /// Whether the look at the computer found a sign-in of this agent, for an agent whose card has no command that says it: a file of the card that is there, or a variable of it that is set (`agents_health`;
    /// never what is in them). The page of the agent says `Signed in. A sign-in was found` then, and the sentence that the word of its line has says that one was found and not confirmed (`list::stand_meaning`).
    pub(in crate::settings_ui) fn agent_signed_in_by_files(&self, agent: welcome::Agent) -> bool {
        let check = agent.spec().first_screen.signed_in;
        // The stock file scan has no evidence about a project override.
        self.default_program(agent)
            && crate::accounts::product_named(agent.title()).is_none_or(|product| self.accounts_page.uses_default_login(product))
            && check.command.is_none()
            && (!check.files.is_empty() || !check.vars.is_empty())
            && self.catalogue.health.get(&agent.id()).is_some_and(|found| found.signed_in == Some(true))
    }

    /// The head owns a refusal. A file is only evidence for the stock program.
    fn agent_page_sign_in_first(&self, row: &Listed<'_>, stand: Stand) -> Option<(SignInSaid, String)> {
        let (agent, name) = (row.agent, row.agent.title());
        let check = agent.spec().first_screen.signed_in;
        let unseen = || (SignInSaid::Unseen, tr_f!("Cursio cannot see whether {name} is signed in.", name = name));
        if stand == Stand::SignIn {
            return None;
        }
        let checked = self.catalogue.checked.get(&row.entry.id);
        match self.catalogue_status_of(&row.entry.id) {
            Some(Some(true)) if checked.is_some_and(|result| result.state == State::Ready)
                || (check.command.is_some() && super::catalogue_page::account_row::product_of(row.entry).is_none()) => {
                Some((SignInSaid::Signed, tr!("Signed in.").to_string()))
            }
            Some(Some(false)) => Some((SignInSaid::NotSigned, tr!("Not signed in.").to_string())),
            Some(Some(true)) => Some(unseen()),
            Some(None) => Some(unseen()),
            None if checked.is_some_and(|result| {
                matches!(result.reply.as_ref(), Some(crate::catalogue::Reply::Initialized { not_required: true, .. }))
            }) => None,
            None if checked.is_none() && matches!(row.state, State::Found | State::Ready) && self.agent_signed_in_by_files(agent) => {
                let computer = crate::this_computer::in_a_sentence();
                Some((SignInSaid::Signed, tr_f!("Signed in. A sign-in of {name} was found on {computer}.", name = name, computer = computer)))
            }
            None => (check.command.is_none() || !self.default_program(agent) || checked.is_some()).then(unseen),
        }
    }

    /// Where the page says whether the agent is signed in. At the top where the agent needs a sign-in. For an agent that takes the person's own provider keys (OpenCode, pi, omp, Hermes Agent: no
    /// account of its own) nowhere, whatever a file of its card shows, until it says that it needs one. For every other agent that is here one quiet row behind the fold: `Signed in` where its own
    /// command or a file of its card shows it, and that Cursio cannot see it where nothing does. An agent whose command has not answered yet has no row: Cursio is about to know.
    fn agent_page_sign_in_place(&self, row: &Listed<'_>, stand: Stand) -> SignInPlace {
        let card = row.agent.spec();
        if stand == Stand::NotInstalled || card.sign_in.is_empty() {
            return SignInPlace::Nowhere;
        }
        let said = self.agent_page_sign_in_first(row, stand);
        if stand == Stand::SignIn || matches!(said, Some((SignInSaid::NotSigned, _))) {
            return SignInPlace::Top;
        }
        match said {
            Some((kind, words)) if !card.first_screen.takes_provider_keys => SignInPlace::Fold(kind, words),
            _ => SignInPlace::Nowhere,
        }
    }

    /// What the page says of the agent's version, kept first on the page: the version that the card knows not to work, and the newest one when that has the same fault, in the block `Version`; and
    /// where a newer version is out, or an update goes, or one ended, ONE line that says so in a word and opens the Updates page (`updates_pointer_row`), which is where the update is listed and run for every
    /// agent (it has the words, the `Update` or `Open in Terminal`, and `Copy details`: this page has no second place for them). The head's own `Update` (the line that mends a version known not to work) is
    /// the one button of an update that this page keeps. Nothing where there is nothing to say.
    fn agent_page_update_says(&self, row: &Listed<'_>, stand: Stand, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let entry = row.entry;
        let (bad, newer, said) = (self.catalogue.bad.get(&entry.id).copied(), self.agent_newer(entry, stand).cloned(), self.agent_said(entry).cloned());
        // The newest version has the same fault: the card's words are under the head and one more line says that an update does not mend it (the head offers none, `update_for_bad`).
        let same = bad.and_then(|_| self.bad_newest(entry)).map(|newest| tr_f!("The newest, {newest}, has this too, so an update does not help until a newer one is checked.", newest = newest));
        let mut items = Vec::new();
        if let Some(words) = bad {
            let line = |words: SharedString, name: &'static str| named(div().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(words), move || name.to_string());
            let lines: Vec<AnyElement> = std::iter::once(line(SharedString::from(tr!(words)), "agent-page-bad").into_any_element())
                .chain(same.map(|words| line(SharedString::from(words), "agent-page-bad-newest").into_any_element()))
                .collect();
            let body = div().w_full().max_w(px(COLUMN_MOST)).flex_none().px(px(controls::MD)).flex().flex_col().gap(px(2.0)).children(lines);
            items.push(Item::Block { label: tr!("Version"), #[cfg(test)] words: "version known bad broken", body: body.into_any_element() });
        }
        // What the Updates page says of this agent: the words of the update that the window follows, or else that a newer version is out and the two versions.
        let (says, hint) = match (&said, &newer) {
            (Some(said), _) => (updates_page::said_says(said), said.words.clone()),
            (None, Some(newer)) => (updates_page::Says::Available, updates_page::newer_hint(newer)),
            (None, None) => return items,
        };
        // The button takes the person to this agent's row of the Updates page and lights it (the name that the row there has is the card's).
        items.push(self.updates_pointer_row(says, hint, "agent-page-newer", "agent-page-updates-open", Some(row.agent.spec().display_name), cx));
        items
    }

    /// What the sentence says: the window that Sign in opens is the agent's own, and the line is the one its card signs in with.
    fn agent_page_sign_in_text(agent: welcome::Agent) -> String {
        // An agent whose Thread signs in at the terminal of its pane says what to do on its own screen in the words that Welcome and the Thread's card use for it (`firstrun::code_words`).
        if let Some(words) = crate::firstrun::settings_sign_in_words(agent.spec()) {
            return words;
        }
        let (name, command) = (agent.title(), agent.spec().sign_in);
        if command.is_empty() {
            tr_f!("Sign in opens {name}\u{2019}s own screen in a tab, where it signs you in.", name = name)
        } else {
            tr_f!("Sign in opens {name}\u{2019}s own screen in a tab, where it signs you in ({command}).", name = name, command = command)
        }
    }

    /// What the block of how to get an agent says Cursio does once the agent is here.
    fn agent_page_set_up_text(agent: welcome::Agent) -> String {
        tr_f!("Cursio sets itself up for {name} once it is here.", name = agent.title())
    }

    /// How to get an agent that is not here: each line that is known with Copy, and what Cursio does once it is here. Cursio runs none of it.
    fn agent_page_get(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let (agent, entry) = (row.agent, row.entry);
        let mono = SharedString::from(self.config.font.family.clone());
        let lines: Vec<AnyElement> = entry
            .how_to_install
            .iter()
            .enumerate()
            .map(|(at, hint)| {
                let copied = self.catalogue.copied.as_ref().is_some_and(|(id, place)| *id == entry.id && *place == at);
                let (id, name) = (entry.id.clone(), format!("agent-page-copy-{}", at + 1));
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(hint.label.clone())))
                    .child(
                        div()
                            .min_w_0()
                            .px(px(controls::MD))
                            .py(px(controls::SM))
                            .shaped(Form::Control)
                            .tone(&theme, Tone::Sunken)
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(theme.text)
                            .child(SharedString::from(hint.command.clone())),
                    )
                    // What THIS way needs of the computer and does not say (dsh's npm line asks for a newer Node, Claude Code's second way is npm's), as one plain sentence under it.
                    .children(
                        crate::firstrun::install_note_of_line(agent, &hint.command)
                            .map(|note| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(tr!(note))), || "agent-page-install-note".to_string())),
                    )
                    .child(div().flex().child(named(
                        widgets::button_of(SharedString::from(name.clone()), &[tr!("Copy"), tr!("Copied")], usize::from(copied), Kind::Secondary, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_copy(&id, at, cx))),
                        move || name,
                    )))
                    .into_any_element()
            })
            .collect();
        let says = Self::agent_page_set_up_text(agent);
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(rhythm::group_label(super::diagnostics_page::kept_told(GET_IT, "name", agent.title()), "", &theme))
            .child(named(
                controls::settings_card(&theme).child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(controls::MD))
                        .p(px(controls::MD))
                        .children(lines)
                        .child(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(says)), || "agent-page-says-set-up".to_string())),
                ),
                || "agent-page-frame-get".to_string(),
            ));
        Item::Block { label: tr!("Get the agent"), #[cfg(test)] words: "get install npm curl download", body: body.into_any_element() }
    }

    // ---- the foot -------------------------------------------------------------------------------

    /// What the page says where there is no agent to show: the catalogue has none of the first screen's.
    fn agent_page_none(&self) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .child(
                controls::state_block(controls::Phase::Empty, controls::Room::Panel, controls::no_agent_found(controls::AgentKind::Thread, controls::Host::ThisMac), &theme)
                    .icon(assets::BOT)
                    .hint(tr!("Install an agent and open this page again, or add one of your own below"))
                    .named("state-catalogue-none"),
            )
            .into_any_element()
    }

    /// What the page of an agent that is not here shows besides how to get it: the program that runs it and its flags, and its homepage and command, in a card of their own (there is no fold: that is
    /// all there is). The same two rows are the end of the group `Program and models` of an agent that is here (`more_program_rows`). The line about the agents on other computers is the same for each
    /// of them and is behind the fold of the Connections tab, once (`agent_page_computers_line`).
    fn agent_page_foot(&self, row: &Listed<'_>, window: &Window, cx: &mut Context<Self>) -> Item {
        let card = controls::settings_card(&self.theme).max_w(px(COLUMN_MOST)).children(self.more_program_rows(row, None, window, cx));
        Item::Card { label: tr!(FRAME_PROGRAM.0), #[cfg(test)] words: FRAME_PROGRAM.1, body: card.into_any_element() }
    }

    // ---- what a script and a test read ------------------------------------------------------------

    /// The lines of the dump of the page: the list as the rows say it, the head, and what was read for the picked agent.
    pub(in crate::settings_ui) fn agent_page_describe(&self) -> String {
        let lines = self.agent_page_lines();
        let listed: Vec<String> = lines.iter().map(|row| format!("{} {}", row.agent.spec().key, self.row_stand(row.entry, &row.state, &row.line).word())).collect();
        let tab = self.agent_tab_shown(&lines);
        let mut out = format!("  agent page: {}\n", listed.join(", "));
        out.push_str(&self.agent_list_describe());
        let selected = self.catalogue.agent_page.selected_vendor().map_or("none", |vendor| vendor.spec().key);
        out.push_str(&format!("  agent tab: {} | selected: {selected}\n", tab.word()));
        let Some(at) = self.agent_page_at(&lines).filter(|_| tab == agent_card::Tab::Agent) else {
            out.push_str(&self.everyone_describe());
            return out;
        };
        let row = &lines[at];
        let stand = self.agent_page_known(row).stand();
        let working = self.row_working(row.entry, &row.line);
        let step = self.row_step(row.entry, &row.line, stand, working.is_some()).map_or("none", Step::label);
        out.push_str(&format!("    picked: {} | {} | {}\n", row.agent.spec().key, head_word(stand, working, self.agent_page_data(row.agent).map(|data| &data.status)), step));
        out.push_str(&self.agent_page_program_describe(row));
        match self.agent_page_sign_in_place(row, stand) {
            // The door at the top: what it says first, where there is a first, and the sentence of where Sign in goes.
            SignInPlace::Top => {
                if let Some((kind, said)) = self.agent_page_sign_in_first(row, stand) {
                    out.push_str(&format!("    {}: {said}\n", kind.dump()));
                }
                out.push_str(&format!("    says: {}\n", Self::agent_page_sign_in_text(row.agent)));
            }
            // The quiet row behind the fold says only whether it is signed in.
            SignInPlace::Fold(kind, said) => out.push_str(&format!("    {}: {said}\n", kind.dump())),
            SignInPlace::Nowhere => {}
        }
        if let Some(words) = self.catalogue.bad.get(&row.entry.id) {
            out.push_str(&format!("    version bad: {words}\n"));
        }
        if stand == Stand::NotInstalled {
            out.push_str(&format!("    get: {} | {} | {}\n", row.agent.title(), row.entry.how_to_install.len(), Self::agent_page_set_up_text(row.agent)));
        }
        let Some(data) = self.agent_page_data(row.agent) else {
            out.push_str("    data: not read\n");
            return out;
        };
        let program = data.program.as_ref().map(|program| format!("{} | {}", program.version.as_deref().unwrap_or("none"), program.place.as_deref().unwrap_or("none"))).unwrap_or_else(|| "absent".to_string());
        out.push_str(&format!("    data: {:?} {} | program {}\n", data.vendor, data.stand.word(), program));
        match &data.file {
            Some(file) => {
                let state = match &file.state {
                    FileState::Found { .. } => "found",
                    FileState::Missing => "missing",
                    FileState::Unreadable(_) => "unreadable",
                };
                out.push_str(&format!("    file: {} ({state})\n", file.label));
            }
            None => out.push_str("    file: none\n"),
        }
        out.push_str(&self.agent_page_start_describe(data));
        out.push_str(&self.agent_page_key_describe(data));
        let fault = if data.status.fault { "fault" } else { "fine" };
        out.push_str(&format!("    status: {fault} | {}\n", data.status.words));
        out.push_str(&self.plan_describe(row, stand));
        out.push_str(&self.agent_page_cursio_describe(row));
        out.push_str(&self.agent_page_has_describe(data));
        out.push_str(&self.agent_page_allowed_describe(data));
        out
    }
}

/// The word of the head of the page: how the agent stands (`rows::word_of`), and where it stands at its one step and the status of Cursio's part in it is a fault, what that is in a person's
/// words and no word of ours: Cursio cannot hear the agent yet (none of its hooks are in place), or hears only part of it (b5340). The head then says WHICH step it is, and not only that there is
/// one, which the frame `Cursio in <Agent>` said two screens down, and `hooks` is the label of that frame's line alone. A fault of another kind (an older extension, a file that cannot be read)
/// is the word of the stand and the words of the fact after a colon. While a press is at work its own word stands alone, and an agent that stands any other way has no step of Cursio's to name.
fn head_word(stand: Stand, working: Option<&'static str>, status: Option<&crate::agent_page::Status>) -> SharedString {
    let word = rows::word_of(stand, working);
    match status {
        Some(status) if stand == Stand::OneStep && working.is_none() && status.fault && !status.words.is_empty() => match status.hears {
            Hears::Not => SharedString::from(tr!("Cursio cannot hear it yet")),
            Hears::Part => SharedString::from(tr!("Cursio hears only part of it")),
            Hears::Other => SharedString::from(format!("{word}: {}", after_a_colon(&status.words))),
        },
        _ => SharedString::from(word),
    }
}

/// A reason that a card words to follow the name of its agent (`it manages its skills with its own gemini skills command, and Cursio has not read where it keeps them`) stands alone as a line of the page, and a line begins with a capital.
fn with_a_capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
