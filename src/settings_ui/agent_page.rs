//! The pages of Settings, Agents (`agent_page`): one row of the agents' marks over the page, which stays where it is while the page scrolls (and goes sideways where the window is narrower than
//! its marks). Its first entry is the page for every agent (`everyone`): what holds for all of them, shown once, and the page that opens with
//! the window. Each of the others is the page of ONE agent: its head (its mark, its name, its version and where it was found, how it stands in one word and, only where the agent cannot be
//! used as it is, the ONE button that mends that), the frames of the rows that are its own (how it starts, how Cursio stands in it), and behind a fold of its own, More, what is rarely changed. It is
//! the one place of an agent: the card that opened under a row of the old list, and the sheet that the Thread opened over itself, are gone, and the doors of the Thread open this page (`show_agent`).
//! A setting is shown once, where it applies: a row that holds for every agent is on the first page and on no other.
//!
//! Nothing here reads a file on the window's thread but the one that a press has just written (`starts`): what the frames say is `agent_page::Data`, put together out of the way of
//! the window when the page is opened and when an agent is picked. The page writes nothing of an agent's own files but the few keys that a card marks as written (the four of Codex's settings
//! file that Cursio always wrote, Cursor Agent's Vim keys and thinking, pi's theme and hiding of thinking) and a rule that a press on `Remove` takes out of a permissions list of Cursor
//! Agent's file, by the press of a person and through the one writer of the settings sheet (`starts`); every other value of the rows of how it starts is a word of Cursio's own table that a
//! start gives the agent. How an agent stands is said in the six words of `welcome::stand` alone, and each button does what it always did (`catalogue_sign_in`, `catalogue_run`,
//! `catalogue_check`, the card's own line typed into a new tab).
//!
//! The frames that are always open are one function each (`frame_starts`, `frame_cursio`), and the fold More is five groups in the same order on every agent (`more`: how Cursio uses the agent,
//! what it has, what it may do without asking, its files, its program and models), each made by the file that knows its facts: what one of them shows can change without touching the others.

use super::rows::Step;
use super::*;
use crate::agent_page::{after_a_colon, Data, Hears, Known, Source};
use crate::agent_sheet::FileState;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;
use crate::design::{Form, Shaped};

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

// The page for every agent, the first entry of the list: what holds for all of them, shown once, under a head of its own.
#[path = "agent_page/everyone.rs"]
pub(in crate::settings_ui) mod everyone;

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
    /// The agent needs a sign-in: the row at the top of the page, whose sentence says where Sign in goes (the head has the button).
    Top,
    /// The agent has an account and Cursio says whether it is signed in, or that it cannot see: one quiet row behind the fold, More (`cursio_sign_in_row`).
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
/// How wide the column of the page is at the most: what the widest card leaves (the card, less the list of pages and the room of the page at both sides; the agents are a row over the
/// page and take none of its width). The head and the frames stand in it and take what the card gives them up to this, and under it where the window has less.
pub(in crate::settings_ui) const COLUMN_MOST: f32 = super::MOST_ACROSS - super::SIDEBAR - 2.0 * controls::XL;
/// The least that Rex Beta's settings window gives the page beside its list of pages (480, the width its detail pane is never made smaller than): the column of the page
/// asks for it where the card can give it.
#[cfg(test)]
pub(in crate::settings_ui) const COLUMN_LEAST: f32 = 480.0;
// What a search lists of the page of an agent, each by its label and its words. The table of the search (`searchable_plan`) and the page read them from here, and the page draws a
// frame with nothing in it until it has read the agent's files (`agent_page_no_lines`), so a search finds a frame at once and takes the person to it where the page has it.
pub(in crate::settings_ui) const FRAME_SIGN_IN: (&str, &str) = (tr_const!("Sign in"), "sign in login account");
pub(in crate::settings_ui) const FRAME_STARTS: (&str, &str) = (tr_const!("How it starts"), "starts model effort mode");
pub(in crate::settings_ui) const FRAME_CURSIO: (&str, &str) = (CURSIO_IN, "cursio hooks skill set up take out opens thread terminal");
// The groups of the fold of the page, More, in the order they are drawn: how Cursio uses the agent, what it has, what it may do without asking, its files, and its program and models. They are listed
// by a search as the frames that were always the rest of the page are.
pub(in crate::settings_ui) const FRAME_TOOLS: (&str, &str) =
    (tr_const!("How Cursio uses it"), "cursio status tools worker helper power level menu place order small jobs model account accounts add sign-in plus");
pub(in crate::settings_ui) const FRAME_HAS: (&str, &str) = (tr_const!("What it has"), "has skills servers rules commands hooks subagents plugins add");
pub(in crate::settings_ui) use allowed::FRAME_ALLOWED;
pub(in crate::settings_ui) const FRAME_FILES: (&str, &str) = (tr_const!("Files"), "settings file open sessions earlier history project resume kept");
pub(in crate::settings_ui) const FRAME_PROGRAM: (&str, &str) = (
    tr_const!("Program and models"),
    "program flags model id models list typed homepage command run runs show hide about computers another computer",
);
/// What the fold of the page of an agent says is in it, under its title.
pub(in crate::settings_ui) const AGENT_MORE_ABOUT: &str = tr_const!("Rarely changed: the menu, tools, files and program");

/// The head over how to get an agent that is not here: a row of the table with the hole `{name}`, kept in a constant so that its English can be filled in by hand (`diagnostics_page::kept_told`).
const GET_IT: &str = tr_const!("Get {name}");
/// The row of the agents' marks is drawn as the row of tabs of the first menu of a Thread is (`chat_ui::agent_tabs`: a tab is 32 points tall, its mark 16, two points between two tabs, the lit one
/// with a line of 2 points under its mark in the ink of the words, and the name on a tip). Here the page that is shown also has a tone behind its mark, the others the tone of a hover.
const TAB_BOX: f32 = 32.0;
/// The mark of an agent in the row.
const TAB_MARK: f32 = 16.0;
/// The gap between two marks of the row.
const TAB_GAP: f32 = 2.0;
/// The mark of an agent in the head.
const HEAD_MARK: f32 = 36.0;
/// How wide the words of the head are asked to be before the account and the button go under them: the name, how the agent stands and where it is, side by side with the account's menu
/// where the column has room for both and one over the other where it has not.
const WORDS_ASKED: f32 = 160.0;

/// What the page of an agent remembers between frames.
#[derive(Default)]
pub(in crate::settings_ui) struct AgentPage {
    /// The agent whose page is shown: none is the page for every agent (`everyone`), which is what opens with the window.
    picked: Option<VendorId>,
    /// The agent whose page was shown last: where a search for a setting of one agent goes while the page for every agent stands (`agent_page_for_row`), and none until one was.
    last: Option<VendorId>,
    /// What was read for the page of this agent, out of the way of the window.
    read: Option<(VendorId, Data)>,
    /// What the last press on a key of the agent's own file did, for each key (by its id in the card), so that its row says it and Undo has what to put back.
    said: Vec<(&'static str, starts::Said)>,
    /// The Thread that Settings was opened from: its agent and the chips it holds, so that the rows of that agent say what the Thread uses. What a Thread that runs holds is what
    /// it began with, so this is taken when the window opens and again when a door of a Thread asks for the page of its agent (`Shell::open_agent_settings`), never while the page is open.
    thread: Option<(VendorId, Vec<crate::chat::Setting>)>,
    /// Where the row of marks over the page is scrolled to: it goes sideways where the window is narrower than its marks.
    list: ScrollHandle,
    /// The mark that the row was last taken to, so that the mark of the agent that is picked is brought into view when that agent changes, whoever picked it (a press, a door of a Thread).
    followed: std::cell::Cell<Option<usize>>,
    _task: Option<Task<()>>,
    /// How many rows the page of the picked agent drew in the two frames that are always open (how it starts, how Cursio stands in it) at the last draw: the rule of the page is six at the most.
    #[cfg(test)]
    rows_own: std::cell::Cell<usize>,
    /// A test's own home and project, so that the read is made at once, on the window's thread, from files that the test made.
    #[cfg(all(test, feature = "offscreen"))]
    source: Option<Source>,
}

/// One agent of the list, as the page has it now.
struct Listed<'a> {
    agent: welcome::Agent,
    entry: &'a Entry,
    state: State,
    line: Line,
}

impl SettingsView {
    /// Whether the page is what the body of the window shows now: not in a search, and not on the sheet of Customize.
    pub(in crate::settings_ui) fn agent_page_shown(&self, searching: bool) -> bool {
        self.page == Page::Agents && !self.sheet && !searching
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
                Some(Listed { agent, entry, state, line })
            })
            .collect()
    }

    /// Where the agent whose page is drawn stands in the list: the one that was picked. None is the page for every agent, which stands while no agent is picked and where the picked one is
    /// not listed.
    fn agent_page_at(&self, lines: &[Listed<'_>]) -> Option<usize> {
        let picked = self.catalogue.agent_page.picked;
        lines.iter().position(|row| Some(row.agent.id()) == picked)
    }

    /// What the window knows of how this agent stands that no file says: what its row knows.
    fn agent_page_known(&self, row: &Listed<'_>) -> Known {
        Known {
            state: row.state.clone(),
            step_left: matches!(row.line.setup, agents_page::Setup::Off | agents_page::Setup::Part(_)),
            known_bad: self.update_for_bad(row.entry),
        }
    }

    /// What the look at the computer found of this agent, with what the page knows laid over it: none until the first look is back.
    fn agent_page_found(&self, row: &Listed<'_>, stand: Stand) -> Option<crate::agents_health::Found> {
        let read = self.catalogue.health.get(&row.agent.id())?;
        let said = self.catalogue.checked.get(&row.entry.id).and_then(|checked| checked.reply.as_ref());
        Some(health::found_for(read, &row.state, said, self.agent_newer(row.entry, stand)))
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

    /// A test's page, told where the files are and the project: the page of the picked agent is read from there at once.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn agent_page_in(&mut self, source: Source, cx: &mut Context<Self>) {
        self.catalogue.agent_page.source = Some(source);
        self.agent_page_ask(cx);
    }

    /// A press on the mark of an agent in the row over the page: the page is the agent's, from its top.
    fn agent_page_pick(&mut self, agent: welcome::Agent, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_open(Some(agent.id()), window, cx);
    }

    /// A press on the first mark of the row over the page: the page for every agent, from its top.
    pub(in crate::settings_ui) fn agent_page_pick_everyone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_open(None, window, cx);
    }

    /// A test's page of the first agent of the list: most of the tests are about the page of one agent, and the window opens on the page for every agent.
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_page_pick_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = self.agent_page_lines().first().map(|row| row.agent.id()) {
            self.agent_page_open(Some(first), window, cx);
        }
    }

    /// The page of one agent, or for every agent where none is asked for, from its top. The agent that is left is remembered (`last`) for a search that needs one.
    fn agent_page_open(&mut self, to: Option<VendorId>, window: &mut Window, cx: &mut Context<Self>) {
        if self.catalogue.agent_page.picked == to {
            return;
        }
        self.catalogue.agent_page.picked = to;
        self.catalogue.agent_page.last = to.or(self.catalogue.agent_page.last);
        self.agent_more_shows_what_is_set(to);
        self.clear_agent_texts(window, cx);
        self.catalogue.agent_page.said.clear();
        self.catalogue.copied = None;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        // A row that a search went to is left behind: the words of this agent are no reason to take the page back to it (`lit_row_moved`).
        self.flash = None;
        self.agent_page_ask(cx);
        cx.notify();
    }

    /// The page of one agent, asked for by a door of a Thread or of the agent's own screen (`Shell::open_agent_settings`): Agents, with this agent picked and its page from the top. Unlike
    /// a press on a row of the list it reads the agent's files again where that agent was picked already: the person may have changed a file since, and the door is a new look. The
    /// keyboard comes to the settings, as it does for the doors of the other pages. The Thread that the door was pressed in is told apart (`agent_page_thread`).
    pub fn show_agent(&mut self, vendor: VendorId, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        self.catalogue.agent_page.picked = Some(vendor);
        self.catalogue.agent_page.last = Some(vendor);
        self.agent_more_shows_what_is_set(Some(vendor));
        self.clear_agent_texts(window, cx);
        self.catalogue.agent_page.said.clear();
        self.catalogue.copied = None;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        // The same as a press on a row of the list: what a search lit is left behind (`lit_row_moved`).
        self.flash = None;
        self.agent_page_ask(cx);
        self.take_keyboard(window, cx);
        cx.notify();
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

    /// Whether the page that stands is the one for every agent (`everyone`): what stands while no agent is picked.
    pub(in crate::settings_ui) fn agent_page_for_all(&self) -> bool {
        self.catalogue.agent_page.picked.is_none()
    }

    /// The page that holds the row that a search, a pointer or a door of the palette goes to, once Agents is open: a frame of one agent's page takes the page of the agent that was shown last (the
    /// first of the list where none was), with More of that page open where the frame stands behind it; every other row of the page is for every agent, so that page stands. The row that is lit
    /// is then on the page that stands.
    pub(in crate::settings_ui) fn agent_page_for_row(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let is_frame = |frames: &[(&'static str, &'static str)]| frames.iter().any(|(label, _)| tr!(*label) == title);
        if is_frame(&everyone::AGENT_FRAMES) {
            if self.catalogue.agent_page.picked.is_none() {
                let to = {
                    let lines = self.agent_page_lines();
                    let thread = self.catalogue.agent_page.thread.as_ref().map(|(vendor, _)| *vendor);
                    let last = self.catalogue.agent_page.last.or(thread).filter(|last| lines.iter().any(|row| row.agent.id() == *last));
                    // Before the list of agents is in, the first of the first screen is the one: the door cannot wait for the list.
                    last.or_else(|| lines.first().map(|row| row.agent.id())).or_else(|| welcome::Agent::all().first().map(|agent| agent.id()))
                };
                if let Some(to) = to {
                    self.agent_page_open(Some(to), window, cx);
                }
            }
            if is_frame(&everyone::AGENT_FRAMES_IN_MORE) {
                self.expanded_advanced.insert(ADVANCED_AGENT);
            }
        } else if title != AGENT_LIST && self.catalogue.agent_page.picked.is_some() {
            self.agent_page_open(None, window, cx);
        }
    }

    /// How many rows the page of the picked agent drew in its two frames that are always open, at the last draw, for a test.
    #[cfg(test)]
    pub(in crate::settings_ui) fn agent_page_rows_own(&self) -> usize {
        self.catalogue.agent_page.rows_own.get()
    }

    /// The agent whose page is picked, and the agent of the Thread that the settings were opened from, for a test.
    #[cfg(test)]
    pub fn agent_page_picked(&self) -> (Option<VendorId>, Option<VendorId>) {
        (self.catalogue.agent_page.picked, self.catalogue.agent_page.thread.as_ref().map(|(vendor, _)| *vendor))
    }

    // ---- what stands round the body ------------------------------------------------------------

    /// The row of the agents' marks and the head round the body that scrolls: they do not scroll with it. Where the window is narrow the head is the first thing of the body instead
    /// (`agent_page_items`) and goes up with it, for a window of 560 points with a pinned head over the page is left with a body of 144; the row of marks, one line tall, stays. Where the page is
    /// not what the window shows the body is given back as it is.
    pub(in crate::settings_ui) fn agent_page_around(&self, scroller: impl IntoElement, narrow: bool, searching: bool, cx: &mut Context<Self>) -> AnyElement {
        let scroller = scroller.into_any_element();
        if !self.agent_page_shown(searching) {
            return scroller;
        }
        let lines = self.agent_page_lines();
        if lines.is_empty() {
            return scroller;
        }
        let at = self.agent_page_at(&lines);
        let theme = self.theme;
        let strip = self.agent_page_strip(&lines, at, cx);
        if narrow {
            return div().flex_1().min_w_0().min_h_0().flex().flex_col().child(strip).child(scroller).into_any_element();
        }
        // The head of the page that stands: the agent's, or the one for every agent.
        let head = match at {
            Some(at) => {
                let row = &lines[at];
                let stand = self.agent_page_known(row).stand();
                let working = self.row_working(row.entry, &row.line);
                let step = self.row_step(row.entry, &row.line, stand, working.is_some());
                self.agent_page_head(row, stand, working, step, true, cx)
            }
            None => self.agent_page_head_everyone(true, cx),
        };
        let rule = div().flex_none().h(px(1.0)).mx(px(controls::XL)).tone(&theme, Tone::Sunken);
        div().flex_1().min_w_0().min_h_0().flex().flex_col().child(strip).child(head).child(rule).child(scroller).into_any_element()
    }

    /// What was read for the page of this agent: none until the read is back, and none of another agent's.
    fn agent_page_data(&self, agent: welcome::Agent) -> Option<&Data> {
        self.catalogue.agent_page.read.as_ref().filter(|(vendor, _)| *vendor == agent.id()).map(|(_, data)| data)
    }

    /// The row of marks over the page: the page for every agent first, then each agent's with the ring of how it stands. It is drawn as the row of tabs of the first menu of a Thread is (`TAB_BOX`):
    /// the mark of the page that stands has a line under it and a tone behind it, and the name of every one is on a tip (the head under the row says the name of the one that stands). The marks are
    /// one line, and where the window is narrower than they are they go sideways, with the fades at their ends that say it goes on, and the mark of the agent that is picked is brought into view when
    /// that agent changes.
    fn agent_page_strip(&self, lines: &[Listed<'_>], at: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        // The first mark is the page for every agent, so the mark of the agent at `n` is the child `n + 1` of the row.
        let place = at.map_or(0, |at| at + 1);
        let mut marks: Vec<AnyElement> = vec![self.agent_page_mark_everyone(at.is_none(), cx)];
        marks.extend(lines.iter().enumerate().map(|(ix, row)| {
            let stand = self.row_stand(row.entry, &row.state, &row.line);
            let agent = row.agent;
            let tile = crate::welcome_ui::agent_tile(theme, agent.title(), TAB_MARK, Some(stand));
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| this.agent_page_pick(agent, window, cx);
            self.agent_page_strip_mark(format!("agent-page-row-{}", agent.spec().key), SharedString::from(agent.title()), tile, Some(ix) == at, press, cx)
        }));
        let scroll = &self.catalogue.agent_page.list;
        // A frame that the row has not been laid out in knows no marks to take it to, so the pick waits for the next one.
        if scroll.bounds().size.width > px(0.0) && self.catalogue.agent_page.followed.replace(Some(place)) != Some(place) {
            agent_follow(scroll, place);
        }
        // The name is on what holds the scroller and not on the scroller: a probe is a child that fills its parent, and in a scroller it goes along with what is scrolled.
        let held = named(
            div()
                .relative()
                .w_full()
                .h(px(TAB_BOX))
                .child(
                    div()
                        .id("agent-page-scroll")
                        .size_full()
                        .flex()
                        .items_center()
                        .gap(px(TAB_GAP))
                        .overflow_x_scroll()
                        .track_scroll(scroll)
                        .children(marks)
                        // Room at the end for the fade, so that the last mark is clear of it where the row is scrolled to its end.
                        .child(div().flex_none().w(px(STRIP_FADE)).h_full()),
                )
                .child(strip_fades(scroll.clone(), Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) })),
            || "agent-page-strip".to_string(),
        );
        // The first mark's own air is taken off the room at the left, so that the mark itself stands where the mark of the head does.
        div().w_full().flex_none().pt(px(controls::SM)).px(px(controls::XL - (TAB_BOX - TAB_MARK) / 2.0)).child(held).into_any_element()
    }

    /// One mark of the row, whatever it is a mark for: a box of `TAB_BOX` with the mark in it and its name on a tip, and where it is the page that stands a tone behind it and a line under it, flat, in
    /// the ink of the words, as under the lit tab of the menu of a Thread.
    fn agent_page_strip_mark(
        &self,
        name: String,
        label: SharedString,
        tile: Div,
        picked: bool,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .id(SharedString::from(name.clone()))
                .relative()
                .size(px(TAB_BOX))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Chip)
                .cursor_pointer()
                .when(picked, |mark| mark.selected_tone(&theme, Tone::Raised))
                // The mark that stands has no tip: the head under the row says its name, and the tip would lie over the second line of that head.
                .when(!picked, |mark| mark.hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised).tooltip(widgets::tip_of(label.to_string(), None, theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)))
                .child(tile)
                .when(picked, |mark| mark.child(div().absolute().bottom_0().left(px(6.0)).right(px(6.0)).h(px(2.0)).bg(theme.text))),
            move || name,
        )
        .into_any_element()
    }

    /// The one door to Customize: at the right of the head of the page for every agent, which is what holds for all of them and what the sheet customizes for each.
    fn agent_page_customize(&self, cx: &mut Context<Self>) -> AnyElement {
        named(
            widgets::button("agents-customize", tr!("Customize agents\u{2026}"), Kind::Quiet, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomize))),
            || "agents-customize".to_string(),
        )
        .into_any_element()
    }

    // ---- the head -------------------------------------------------------------------------------

    /// The head of the agent: 56 points at the least and as tall as its lines, over the page, with its mark, its name and how it stands in one word, under them where it is and what version, and at the
    /// right the ONE button, only where the agent cannot be used as it is. Pinned over the body it has the side room of the page (`padded`); as the first thing of a narrow body it has
    /// the body's own.
    fn agent_page_head(&self, row: &Listed<'_>, stand: Stand, working: Option<&'static str>, step: Option<Step>, padded: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = row.agent;
        let program = self.agent_page_data(agent).and_then(|data| data.program.as_ref());
        let found = program.and_then(|program| match (&program.version, &program.place) {
            (Some(version), Some(place)) => Some(format!("{version} \u{b7} {place}")),
            (Some(only), None) | (None, Some(only)) => Some(only.clone()),
            (None, None) => None,
        });
        let words = div().flex_grow(1.0).flex_shrink(1.0).flex_basis(px(WORDS_ASKED)).min_w_0().child(
            // The name is the one thing of the head that never gives way. The word of how it stands is beside it where the room of the column has both, and under it where it has not (the
            // account's chip and the button take their share first, and the word beside the name cut it to `Clau…`); a word that needs three lines takes them and the head grows by them.
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(controls::SM))
                .text_size(px(13.5))
                .line_height(px(17.0))
                .child(named(
                    div().max_w_full().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(agent.title())),
                    || "agent-page-name".to_string(),
                ))
                .child(named(
                    div()
                        .max_w_full()
                        .min_w_0()
                        .text_color(rows::tone_of(stand, working.is_some(), &theme))
                        .child(head_word(stand, working, self.agent_page_data(agent).map(|data| &data.status))),
                    || "agent-page-word".to_string(),
                )),
        );
        let action = step.and_then(|step| self.agent_page_action(&row.entry.id, step, cx));
        // The account in use, where the agent has accounts: a menu of them that ends in Add account.
        let account = self.agent_page_account(row, cx);
        // The words, the account and the button are ONE flow that wraps: where the column has not the room for all three side by side the account and the button go under the words, so that
        // the sentence of what to do (`Cursio cannot hear it yet`) is never cut. Nothing is cut with an ellipsis: the words take the lines they need and the head is as tall as they are.
        let flow = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(controls::MD))
            .gap_y(px(controls::SM))
            .child(words)
            .children(account.map(|menu| div().flex_none().child(menu)))
            .children(action.map(|button| div().flex_none().child(button)));
        // Where the program is and what version stands UNDER the whole flow, so that it has the width of the column and not what the account's chip leaves of it: it wraps, it is not cut.
        let right = div().flex_1().min_w_0().flex().flex_col().child(flow).when_some(found, |column, found| {
            column.child(named(
                div().min_w_0().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(found)),
                || "agent-page-where".to_string(),
            ))
        });
        named(
            div()
                .w_full()
                .min_h(px(HEAD_HEIGHT))
                .py(px(controls::XS))
                .flex_none()
                .when(padded, |head| head.px(px(controls::XL)))
                .flex()
                .items_center()
                .child(named(
                    div()
                        .w_full()
                        .max_w(px(COLUMN_MOST))
                        .flex()
                        .items_center()
                        .gap(px(controls::MD))
                        .child(crate::welcome_ui::agent_tile(theme, agent.title(), HEAD_MARK, Some(stand)))
                        .child(right),
                    || "agent-page-column".to_string(),
                )),
            || "agent-page-head".to_string(),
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

    /// What the body holds. Where no agent is picked it is the page for every agent: the card of what holds for all of them and what stands under it (`everyone_items`), then the fold More of what
    /// no agent owns. For an agent it is what is said first of how it stands, the frames of the rows that are its own (how it starts, how Cursio stands in it), and behind a fold of its own, More,
    /// what is rarely changed: its file and models, its tools from Cursio and its menu and accounts, what it has and may do, its sessions, and its homepage and command.
    pub(in crate::settings_ui) fn agent_page_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        for problem in &self.catalogue.merged.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        let lines = self.agent_page_lines();
        // Where the window is narrow the head is the first thing of the body (only the row of marks is pinned: `agent_page_around`). It has no label: a search does not list it.
        let wraps = self.rows_wrap.get() && !self.sheet;
        let Some(at) = self.agent_page_at(&lines) else {
            if lines.is_empty() {
                // No agent of the first screen is in the catalogue at all (a catalogue that could not be read): the page says so, and the rest stands as it does with agents.
                items.push(Item::Block { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: self.agent_page_none() });
            } else {
                if wraps {
                    items.push(Item::Block { label: "", words: "", body: self.agent_page_head_everyone(false, cx) });
                }
                items.push(self.agent_page_list_mark());
            }
            let (card, more) = self.teach_rows(cx);
            items.extend(self.everyone_items(window, card, cx));
            items.push(self.agents_more(window, more, cx));
            return items;
        };
        #[cfg(test)]
        self.catalogue.agent_page.rows_own.set(0);
        let row = &lines[at];
        let stand = self.agent_page_known(row).stand();
        let data = self.agent_page_data(row.agent);
        if wraps {
            let working = self.row_working(row.entry, &row.line);
            let step = self.row_step(row.entry, &row.line, stand, working.is_some());
            items.push(Item::Block { label: "", words: "", body: self.agent_page_head(row, stand, working, step, false, cx) });
        }
        // The row of marks and the head are not in the body, so what a search for an agent, for how it stands or for what can be done with it finds is a line of no height at the top of the page.
        items.push(self.agent_page_list_mark());
        // What is behind the fold of the page: the groups of what is rarely changed, the same on every agent (`more`).
        let more: Vec<Item>;
        match stand {
            // Nothing of an agent that is not here is shown but how to get it, where its page is on the web and the program that runs it. That is three lines and no more, so there is no fold.
            Stand::NotInstalled => {
                items.push(self.agent_page_get(row, cx));
                items.push(self.agent_page_foot(row, window, cx));
                return items;
            }
            _ => {
                // The door of the sign-in is a row of the page only where the agent needs one; where it has an account it is one quiet row behind the fold, and an agent that takes the person's
                // own provider keys has none. The frame stands in the table of the search either way, as one with no height.
                items.push(self.agent_page_sign_in_says(row, stand, cx).unwrap_or_else(|| self.agent_page_no_lines(FRAME_SIGN_IN)));
                items.extend(self.agent_page_update_says(row, stand, cx));
                if let Some(data) = data {
                    let (start, has_model) = self.agent_page_start_lines(row, data, cx);
                    items.push(self.frame_starts(start).unwrap_or_else(|| self.agent_page_no_lines(FRAME_STARTS)));
                    items.push(self.frame_cursio(row, cx).unwrap_or_else(|| self.agent_page_no_lines(FRAME_CURSIO)));
                    more = self.agent_more_items(row, data, has_model, window, cx);
                } else {
                    items.extend([FRAME_STARTS, FRAME_CURSIO].map(|frame| self.agent_page_no_lines(frame)));
                    more = Self::agent_more_unread();
                }
            }
        }
        items.push(self.advanced_titled(ADVANCED_AGENT, tr!("More"), tr!(AGENT_MORE_ABOUT), more, cx));
        items
    }

    /// A frame with nothing in it, as a block with no height: listed by its label and its words as the frame is, so that a search finds it at once, the table of the search says the same before the
    /// page has read the agent's files and after it, and an agent that has no row of a kind is not given an empty card.
    fn agent_page_no_lines(&self, (label, words): (&'static str, &'static str)) -> Item {
        // `Within`, not an empty `Block`: a block takes the room that a section has over it whatever its height, and each frame with nothing in it was a band of blank page under the head.
        // Only while a search has just gone to the frame is it a block of no height, so that the light has a place to stand: a hit that lit nothing left the person with no sign of where it went.
        let title = tr!(label);
        if self.agent_page_gone_to(title) {
            Item::Block { label: title, words, body: div().into_any_element() }
        } else {
            Item::Within { title, detail: String::new(), words }
        }
    }

    /// The same for the line that stands for the row of agents and the head over the page (`AGENT_LIST`), which a search for an agent or for how one stands finds the page by.
    fn agent_page_list_mark(&self) -> Item {
        if self.agent_page_gone_to(AGENT_LIST) {
            Item::Block { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: div().into_any_element() }
        } else {
            Item::Within { title: AGENT_LIST, detail: String::new(), words: AGENT_LIST_WORDS }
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
        let theme = self.theme;
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(rhythm::group_label(heading, "", &theme))
            .child(named(controls::settings_card(&theme).children(lines), move || format!("agent-page-frame-{name}")));
        Item::Block { label, words, body: body.into_any_element() }
    }

    /// The frame of how it starts: the rows of what a Thread of the agent is started with (Model, Effort, Mode) and the sentence of where a pick goes; for omp, the door to its own sheet. None for an
    /// agent that has none of these. The agent's file, its program and its models are behind the fold (`more`).
    fn frame_starts(&self, lines: Vec<AnyElement>) -> Option<Item> {
        (!lines.is_empty()).then(|| self.agent_page_frame(tr!(FRAME_STARTS.0), FRAME_STARTS.1, "starts", lines))
    }

    // ---- the states -----------------------------------------------------------------------------

    /// The door `Sign in` at the top of the page, drawn only where the agent NEEDS a sign-in (it said so, or its own command said that it is signed out): where it goes and the line that signs in there.
    /// An agent that is signed in, or that Cursio cannot see, has one quiet row behind the fold instead (`cursio_sign_in_row`), and one that has no account to sign in to has none. The button is the head's
    /// own where the head has a `Sign in` (the agent said it needs one), and is not drawn twice; it opens the agent's own screen in a tab, as that one does, and Cursio reads nothing of what is typed there.
    /// None where the page does not need the door.
    fn agent_page_sign_in_says(&self, row: &Listed<'_>, stand: Stand, cx: &mut Context<Self>) -> Option<Item> {
        let theme = self.theme;
        if self.agent_page_sign_in_place(row, stand) != SignInPlace::Top {
            return None;
        }
        let working = self.row_working(row.entry, &row.line);
        let step = self.row_step(row.entry, &row.line, stand, working.is_some());
        let line = |name: &'static str, words: String| {
            named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(words)), move || name.to_string()).into_any_element()
        };
        let lines: Vec<AnyElement> = self
            .agent_page_sign_in_first(row, stand)
            .map(|(kind, words)| line(kind.probe(), words))
            .into_iter()
            .chain([line("agent-page-says-sign-in", Self::agent_page_sign_in_text(row.agent))])
            .collect();
        let button = (!matches!(step, Some(Step::SignIn | Step::OpenInTab)) && working.is_none()).then(|| {
            let id = row.entry.id.clone();
            named(
                widgets::button("agent-page-sign-in", tr!("Sign in"), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_sign_in(&id, cx))),
                || "agent-page-sign-in".to_string(),
            )
        });
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).children(lines))
            .children(button.map(|button| div().flex_none().child(button)));
        Some(Item::Block { label: tr!(FRAME_SIGN_IN.0), words: FRAME_SIGN_IN.1, body: body.into_any_element() })
    }

    /// What the door `Sign in` says first of whether the agent is signed in, and nothing where the head already says it. What the agent's own status command said stands first, `Signed in` or
    /// `Not signed in` (Cursor Agent and Devin have one that their cards say how to read: `firstrun::ask_signed_in`); then, for an agent whose card has no command, a sign-in that its files or
    /// variables show (`Signed in`, with what showed it), and where nothing says, that Cursio cannot see it. An agent whose command has not answered yet, and Claude Code and Codex (whose
    /// command is the word of their head), say nothing here, and none says that Cursio cannot see it once the agent has said that it needs the sign-in, for then Cursio is told.
    fn agent_page_sign_in_first(&self, row: &Listed<'_>, stand: Stand) -> Option<(SignInSaid, String)> {
        let (agent, name) = (row.agent, row.agent.title());
        let check = agent.spec().first_screen.signed_in;
        // What the look at the computer found (`agents_health`: a file of the card that is there, or a variable of it that is set; never what is in them).
        let seen_by_files = (!check.files.is_empty() || !check.vars.is_empty()) && self.catalogue.health.get(&agent.id()).is_some_and(|found| found.signed_in == Some(true));
        let unseen = || (SignInSaid::Unseen, tr_f!("Cursio cannot see whether {name} is signed in.", name = name));
        match self.catalogue_status_of(&row.entry.id) {
            Some(Some(true)) => Some((SignInSaid::Signed, tr!("Signed in.").to_string())),
            _ if stand == Stand::SignIn => None,
            Some(Some(false)) => Some((SignInSaid::NotSigned, tr!("Not signed in.").to_string())),
            _ if check.command.is_none() && seen_by_files => Some((SignInSaid::Signed, tr_f!("Signed in. A sign-in of {name} was found on this Mac.", name = name))),
            Some(None) => Some(unseen()),
            None => check.command.is_none().then(unseen),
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

    /// What the old row said under the agent's name of its version, kept first on the page: the version that the card knows not to work, a newer version that the check found (`2.1.9 is
    /// out, you have 2.1.2`) or, in place of it, what the window says of the update it follows (what the list of notices says at this stage). One block with its lines in the quiet ink and the
    /// `Update` of the notice beside them, where no step is at work and the card has a line that was verified; an agent whose card has none is told and has no button. The head's own
    /// button is another door (`Sign in`, `Set up`), and the `Update` stands beside the words that say a newer version is out whatever the head offers: the only one it is not drawn beside
    /// is the head's own `Update`, the line that mends a version known not to work, so that no page has two (b5343). None where there is nothing to say.
    fn agent_page_update_says(&self, row: &Listed<'_>, stand: Stand, cx: &mut Context<Self>) -> Option<Item> {
        let theme = self.theme;
        let entry = row.entry;
        let working = self.row_working(entry, &row.line);
        let step = self.row_step(entry, &row.line, stand, working.is_some());
        let (bad, newer, said) = (self.catalogue.bad.get(&entry.id).copied(), self.agent_newer(entry, stand).cloned(), self.agent_said(entry).cloned());
        // The newest version has the same fault: the card's words are under the head and one more line says that an update does not mend it (the head offers none, `update_for_bad`).
        let same = bad.and_then(|_| self.bad_newest(entry)).map(|newest| tr_f!("The newest, {newest}, has this too, so an update does not help until a newer one is checked.", newest = newest));
        let told = said.as_ref().map(|said| said.words.clone()).or_else(|| newer.as_ref().map(|newer| newer.drawn()));
        if bad.is_none() && told.is_none() {
            return None;
        }
        // A jump to a newer major line is typed and never run: its button is the Terminal's from the start.
        let jump = newer.as_ref().is_some_and(|newer| newer.major().is_some());
        let update = newer
            .as_ref()
            .filter(|_| !matches!(step, Some(Step::Update(_))) && working.is_none() && said.as_ref().is_none_or(|said| said.button))
            .and_then(|newer| newer.line.map(|_| newer.vendor.spec().key))
            .map(|key| {
                // An update that ran in place and needs the person: the same button opens the agent's own Terminal, and says so.
                let label = if jump || said.as_ref().is_some_and(|said| said.terminal) { tr!("Open in Terminal") } else { tr!("Update") };
                named(
                    widgets::button("agent-page-update", label, Kind::Secondary, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::UpdateAgent(key)))),
                    || "agent-page-update".to_string(),
                )
            });
        let lines: Vec<AnyElement> = bad
            .map(|words| named(div().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(tr!(words))), || "agent-page-bad".to_string()).into_any_element())
            .into_iter()
            .chain(same.map(|words| named(div().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(words)), || "agent-page-bad-newest".to_string()).into_any_element()))
            .chain(told.map(|words| named(div().min_w_0().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(words)), || "agent-page-newer".to_string()).into_any_element()))
            .collect();
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).children(lines))
            .children(update.map(|button| div().flex_none().child(button)));
        Some(Item::Block { label: tr!("Version"), words: "version update updates newer out known bad broken", body: body.into_any_element() })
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
                        widgets::button(SharedString::from(name.clone()), if copied { tr!("Copied") } else { tr!("Copy") }, Kind::Secondary, theme)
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
        Item::Block { label: tr!("Get the agent"), words: "get install npm curl download", body: body.into_any_element() }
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
    /// of them and is on the page for every agent (`everyone_items`).
    fn agent_page_foot(&self, row: &Listed<'_>, window: &Window, cx: &mut Context<Self>) -> Item {
        let card = controls::settings_card(&self.theme).max_w(px(COLUMN_MOST)).children(self.more_program_rows(row, None, window, cx));
        Item::Card { label: tr!(FRAME_PROGRAM.0), words: FRAME_PROGRAM.1, body: card.into_any_element() }
    }

    // ---- what a script and a test read ------------------------------------------------------------

    /// The lines of the dump of the page: the list as the rows say it, the head, and what was read for the picked agent.
    pub(in crate::settings_ui) fn agent_page_describe(&self) -> String {
        let lines = self.agent_page_lines();
        let listed: Vec<String> = lines.iter().map(|row| format!("{} {}", row.agent.spec().key, self.row_stand(row.entry, &row.state, &row.line).word())).collect();
        let mut out = format!("  agent page: {}\n", listed.join(", "));
        let Some(at) = self.agent_page_at(&lines) else {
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

/// Takes the row of marks to the mark `at` that has just been picked, when it lies before or after the view: to the mark before it or after it (the first two, the page for every agent and the first
/// agent: to the start), because `scroll_to_item` scrolls the least that shows a child whole and so leaves the mark itself at the very end, under the fade that says the row goes on.
fn agent_follow(scroll: &ScrollHandle, at: usize) {
    let (view, moved) = (scroll.bounds(), scroll.offset().x);
    match scroll.bounds_for_item(at) {
        Some(mark) if mark.left() + moved < view.left() && at <= 1 => scroll.set_offset(Default::default()),
        Some(mark) if mark.left() + moved < view.left() => scroll.scroll_to_item(at - 1),
        Some(mark) if mark.right() + moved > view.right() => scroll.scroll_to_item((at + 1).min(scroll.children_count().saturating_sub(1))),
        _ => {}
    }
}

/// How wide the fade at an end of the row of marks is: a little over one mark, so that the mark it cuts still reads.
const STRIP_FADE: f32 = 24.0;

/// Fades over the two ends of the row of marks where it goes on, from nothing to the card's own colour, so that the last mark that fits is seen to go on and not to end there (the list of pages
/// does the same at its top and its foot: `page_list_fades`). They are painted after the row is laid out, in the frame that laid it out: what a view reads of a scroll when it is built is the last frame's.
fn strip_fades(scroll: ScrollHandle, ground: Hsla) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (before, after) = page_list_edges(f32::from(scroll.offset().x), f32::from(scroll.max_offset().x));
            let clear = Hsla { a: 0.0, ..ground };
            let band = gpui_kit::size(px(STRIP_FADE).min(bounds.size.width), bounds.size.height);
            let fade = |from: Hsla, to: Hsla| gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0));
            if before {
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(bounds.origin, band), fade(ground, clear)));
            }
            if after {
                let origin = gpui_kit::point(bounds.right() - band.width, bounds.origin.y);
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(origin, band), fade(clear, ground)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}
