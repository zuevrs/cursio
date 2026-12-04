//! The pages of Settings, Agents (`agent_page`): a list at the left that stays where it is while the page scrolls (and scrolls by itself where the window is lower than its rows; in a window
//! narrower than 760 points, a strip of the marks over the page). Its first entry is the page for every agent (`everyone`): what holds for all of them, shown once, and the page that opens with
//! the window. Each of the others is the page of ONE agent: its head (its mark, its name, its version and where it was found, how it stands in one word and, only where the agent cannot be
//! used as it is, the ONE button that mends that), the frames of the rows that are its own (how it starts, how Cursio stands in it), and behind a fold of its own, More, what is rarely changed. It is
//! the one place of an agent: the card that opened under a row of the old list, and the sheet that the Thread opened over itself, are gone, and the doors of the Thread open this page (`show_agent`).
//! A setting is shown once, where it applies: a row that holds for every agent is on the first page and on no other.
//!
//! Nothing here reads a file on the window's thread but the one that a press has just written (`starts`): what the frames say is `agent_page::Data`, put together out of the way of
//! the window when the page is opened and when an agent is picked. The page writes nothing of an agent's own files but the four keys of Codex's settings file that Cursio ever
//! writes, by the press of a person and through the one writer of the settings sheet (`starts`); every other value of the rows of how it starts is a word of Cursio's own table that a
//! start gives the agent. How an agent stands is said in the six words of `welcome::stand` alone, and each button does what it always did (`catalogue_sign_in`, `catalogue_run`,
//! `catalogue_check`, the card's own line typed into a new tab).
//!
//! The frames are one function each (`frame_starts`, `frame_cursio`, `frame_files`, `frame_tools`, `frame_has`, `frame_allowed`, `frame_sessions`): what one of them shows can change without
//! touching the others.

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

// The frame `Cursio in <Agent>` (its hooks and skill, what is wrong with how it stands, how it opens) and the section behind the fold, `Tools, menu and accounts` (the status, the level of
// Cursio's tools for the agent, what a helper may do, its place in the `+` menu, the model for small jobs and the accounts), with the menu of the account for the head.
#[path = "agent_page/cursio.rs"]
mod cursio;

// The frames `What it has` (a line for each kind that the agent has, with the names and the count, and a press to Customize on that kind) and `Sessions` (what the project has of the
// agent's sessions, and where it keeps them).
#[path = "agent_page/has.rs"]
mod has;

// The lines of the models (`Model id`, `Models in the list`), which stand in the section of the file behind the fold, and the fields of the page that take a typed word.
#[path = "agent_page/texts.rs"]
pub(in crate::settings_ui) mod texts;

// The frame `Allowed`: what the agent's own rules let it do without asking, and what Cursio was told to allow for the Thread in front, each of which can be forgotten.
#[path = "agent_page/allowed.rs"]
pub(in crate::settings_ui) mod allowed;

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

/// How wide the list of agents is, in points.
pub(in crate::settings_ui) const LIST_WIDTH: f32 = 176.0;
/// How tall the head of the agent is at the least: it is as tall as its lines need where they are more than one line of the word, one line of the place and the mark.
pub(in crate::settings_ui) const HEAD_HEIGHT: f32 = 56.0;
/// How wide the column of the page is at the most: what the widest card leaves beside the list of agents (the card, less the list of pages, the list of agents and its line, and
/// the room of the page at both sides). The head and the frames stand in it and take what the card gives them up to this, and under it where the window has less.
pub(in crate::settings_ui) const COLUMN_MOST: f32 = super::MOST_ACROSS - super::SIDEBAR - LIST_WIDTH - 1.0 - 2.0 * controls::XL;
/// The least that Rex Beta's settings window gives the page beside its list of pages (480, the width its detail pane is never made smaller than): the column of the page
/// asks for it where the card can give it.
#[cfg(test)]
pub(in crate::settings_ui) const COLUMN_LEAST: f32 = 480.0;
// What a search lists of the page of an agent, each by its label and its words. The table of the search (`searchable_plan`) and the page read them from here, and the page draws a
// frame with nothing in it until it has read the agent's files (`agent_page_no_lines`), so a search finds a frame at once and takes the person to it where the page has it.
pub(in crate::settings_ui) const FRAME_SIGN_IN: (&str, &str) = (tr_const!("Sign in"), "sign in login account");
pub(in crate::settings_ui) const FRAME_STARTS: (&str, &str) = (tr_const!("How it starts"), "starts model effort mode");
pub(in crate::settings_ui) const FRAME_CURSIO: (&str, &str) = (CURSIO_IN, "cursio hooks skill set up take out opens thread terminal");
// The frames that stand behind the fold of the page, More: the file of the agent and its models, what Cursio gives it and says of it, and the frames that were always the rest of the page.
pub(in crate::settings_ui) const FRAME_FILES: (&str, &str) = (tr_const!("Settings file and models"), "settings file open model id models list typed");
pub(in crate::settings_ui) const FRAME_TOOLS: (&str, &str) =
    (tr_const!("Tools, menu and accounts"), "status tools worker helper power level menu place order small jobs model account accounts add sign-in");
pub(in crate::settings_ui) const FRAME_HAS: (&str, &str) = (tr_const!("What it has"), "has skills servers rules commands hooks subagents plugins add");
pub(in crate::settings_ui) const FRAME_SESSIONS: (&str, &str) = (tr_const!("Sessions"), "sessions earlier history project resume");
pub(in crate::settings_ui) use allowed::FRAME_ALLOWED;
pub(in crate::settings_ui) const FOOT: (&str, &str) = (tr_const!("Homepage and command"), "homepage command run runs show hide about computers another computer program flags");
/// What the fold of the page of an agent says is in it, under its title.
pub(in crate::settings_ui) const AGENT_MORE_ABOUT: &str = tr_const!("Its files, tools, menu, what it has, sessions and program");

/// The mark of an agent in the list, in the strip and in the head.
/// The head over how to get an agent that is not here: a row of the table with the hole `{name}`, kept in a constant so that its English can be filled in by hand (`diagnostics_page::kept_told`).
const GET_IT: &str = tr_const!("Get {name}");
const LIST_MARK: f32 = 24.0;
const STRIP_MARK: f32 = 28.0;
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
    /// Where the list at the left is scrolled to: it scrolls by itself where the window is lower than its rows and the door under them.
    list: ScrollHandle,
    /// The row that the list was last taken to, so that the row of the agent that is picked is brought into view when that agent changes, whoever picked it (a press, a door of a Thread).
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
    /// for each has a page of its own. An agent that the catalogue has no entry for has no row.
    fn agent_page_lines(&self) -> Vec<Listed<'_>> {
        let places = self.setup_places();
        welcome::Agent::all()
            .iter()
            .copied()
            .filter_map(|agent| {
                let entry = self.catalogue_entries().iter().find(|entry| !entry.own && agents_page::follows(entry) == Some(agent))?;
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
            known_bad: self.catalogue.bad.contains_key(&row.entry.id),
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

    /// A press on a row of the list, or on a mark of the strip: the page is the agent's, from its top.
    fn agent_page_pick(&mut self, agent: welcome::Agent, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_open(Some(agent.id()), window, cx);
    }

    /// A press on the first row of the list, or on the first mark of the strip: the page for every agent, from its top.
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
        if vendor.is_some_and(|vendor| self.agent_more_is_set(vendor)) {
            self.expanded_advanced.insert(ADVANCED_AGENT);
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

    /// The list and the head around the body that scrolls: they do not scroll with it. Where the window is narrow nothing stands round the body: the strip of the marks and the head are
    /// its first things (`agent_page_items`) and go up with it, for a window of 560 points with a pinned head over the page is left with a body of 144 and with a pinned strip over
    /// it too with 84. Where the page is not what the window shows the body is given back as it is.
    pub(in crate::settings_ui) fn agent_page_around(&self, scroller: impl IntoElement, narrow: bool, searching: bool, cx: &mut Context<Self>) -> AnyElement {
        let scroller = scroller.into_any_element();
        if narrow || !self.agent_page_shown(searching) {
            return scroller;
        }
        let lines = self.agent_page_lines();
        if lines.is_empty() {
            return scroller;
        }
        let at = self.agent_page_at(&lines);
        let theme = self.theme;
        // The head of the page that stands: the agent's, or the one for every agent.
        let head = match at {
            Some(at) => {
                let row = &lines[at];
                let stand = self.agent_page_known(row).stand();
                let working = self.row_working(row.entry, &row.line);
                let step = self.row_step(row.entry, &row.line, stand, working.is_some());
                self.agent_page_head(row, stand, working, step, true, cx)
            }
            None => self.agent_page_head_everyone(true),
        };
        let rule = div().flex_none().h(px(1.0)).mx(px(controls::XL)).tone(&theme, Tone::Sunken);
        let column = div().flex_1().min_w_0().min_h_0().flex().flex_col().child(head).child(rule).child(scroller);
        // A hairline between the list and the page: the list is a place of its own, and the page that scrolls is the other.
        let side = div().flex_none().w(px(1.0)).my(px(controls::MD)).tone(&theme, Tone::Sunken);
        div().flex_1().min_h_0().flex().flex_row().child(self.agent_page_list(&lines, at, cx)).child(side).child(column).into_any_element()
    }

    /// What was read for the page of this agent: none until the read is back, and none of another agent's.
    fn agent_page_data(&self, agent: welcome::Agent) -> Option<&Data> {
        self.catalogue.agent_page.read.as_ref().filter(|(vendor, _)| *vendor == agent.id()).map(|(_, data)| data)
    }

    /// The list at the left: a row for each agent, its mark with the dot of how it stands and its name, and under the rows the one door to Customize. It scrolls by itself where the window is
    /// lower than its rows and the door (a window of 800 x 290 shows five of them: the rest were laid out under the foot of the card, out of reach), with the bar and the fades at its edges
    /// that the list of pages has to say that it goes on, and the row of the agent that is picked is brought into view when that agent changes. The page does not scroll with it.
    fn agent_page_list(&self, lines: &[Listed<'_>], at: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        // The first row is the page for every agent, so the row of the agent at `n` is the child `n + 1` of the list.
        let place = at.map_or(0, |at| at + 1);
        let mut rows: Vec<AnyElement> = vec![self.agent_page_list_row_everyone(at.is_none(), cx)];
        rows.extend(lines.iter().enumerate().map(|(ix, row)| self.agent_page_list_row(row, Some(ix) == at, cx)));
        let theme = self.theme;
        let scroll = &self.catalogue.agent_page.list;
        // A frame that the list has not been laid out in knows no rows to take it to, so the pick waits for the next one.
        if scroll.bounds().size.height > px(0.0) && self.catalogue.agent_page.followed.replace(Some(place)) != Some(place) {
            agent_follow(scroll, place);
        }
        // The name is on what holds the scroller and not on the scroller: a probe is a child that fills its parent, and in a scroller it goes up and down with what is scrolled.
        let held = named(
            widgets::scrolling(
                div()
                    .id("agent-page-scroll")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(controls::XS))
                    .px(px(controls::SM))
                    .pt(px(controls::MD))
                    .pb(px(controls::MD))
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .children(rows)
                    .child(div().flex_none().mt(px(controls::SM)).child(self.agent_page_customize(cx))),
                scroll,
            )
            .child(page_list_fades(scroll.clone(), Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) })),
            || "agent-page-list".to_string(),
        );
        div().w(px(LIST_WIDTH)).flex_none().flex().flex_col().child(held).into_any_element()
    }

    /// One row of the list: the agent's.
    fn agent_page_list_row(&self, row: &Listed<'_>, picked: bool, cx: &mut Context<Self>) -> AnyElement {
        let stand = self.row_stand(row.entry, &row.state, &row.line);
        let agent = row.agent;
        let tile = crate::welcome_ui::agent_tile(self.theme, agent.title(), LIST_MARK, Some(stand));
        self.agent_page_list_line(format!("agent-page-row-{}", agent.spec().key), SharedString::from(agent.title()), tile, picked, move |this, window, cx| this.agent_page_pick(agent, window, cx), cx)
    }

    /// One row of the list, whatever it is a row for: its mark and its name, lit where it is the page that stands.
    fn agent_page_list_line(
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
                .w_full()
                .h(px(crate::scale::row_height(crate::scale::Row::Palette)))
                .flex_none()
                .px(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .shaped(Form::Control)
                .cursor_pointer()
                .text_size(px(13.0))
                .text_color(if picked { theme.text } else { theme.text_dim })
                .when(picked, |line| line.selected_tone(&theme, Tone::Raised))
                .when(!picked, |line| line.hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)))
                .child(tile)
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(label)),
            move || name,
        )
        .into_any_element()
    }

    /// The strip of the marks at the top of the body, where the window is too narrow for the list: the first is the page for every agent, then each agent's with the dot of how it stands. The body
    /// has the side room.
    fn agent_page_strip(&self, lines: &[Listed<'_>], at: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut marks: Vec<AnyElement> = vec![self.agent_page_mark_everyone(at.is_none(), cx)];
        marks.extend(lines.iter().enumerate().map(|(ix, row)| {
            let stand = self.row_stand(row.entry, &row.state, &row.line);
            let agent = row.agent;
            let tile = crate::welcome_ui::agent_tile(theme, agent.title(), STRIP_MARK, Some(stand));
            self.agent_page_strip_mark(format!("agent-page-mark-{}", agent.spec().key), tile, Some(ix) == at, move |this, window, cx| this.agent_page_pick(agent, window, cx), cx)
        }));
        named(
            div().w_full().flex_none().flex().flex_wrap().gap(px(controls::XS)).py(px(controls::SM)).children(marks),
            || "agent-page-strip".to_string(),
        )
        .into_any_element()
    }

    /// One mark of the strip, whatever it is a mark for.
    fn agent_page_strip_mark(
        &self,
        name: String,
        tile: Div,
        picked: bool,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .id(SharedString::from(name.clone()))
                .size(px(STRIP_MARK + 2.0 * controls::XS))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Control)
                .cursor_pointer()
                .when(picked, |mark| mark.selected_tone(&theme, Tone::Raised))
                .when(!picked, |mark| mark.hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)))
                .child(tile),
            move || name,
        )
        .into_any_element()
    }

    /// The one door to Customize: under the list where there is a list, and at the foot of the page where there is a strip.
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
        // Where the window is narrow the strip of the marks and the head are the first things of the body (nothing is pinned: `agent_page_around`). They have no label: a search does not list them.
        let wraps = self.rows_wrap.get() && !self.sheet;
        let Some(at) = self.agent_page_at(&lines) else {
            if lines.is_empty() {
                // No agent of the first screen is in the catalogue at all (a catalogue that could not be read): the page says so, and the rest stands as it does with agents.
                items.push(Item::Block { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: self.agent_page_none() });
            } else {
                if wraps {
                    items.push(Item::Block { label: "", words: "", body: self.agent_page_strip(&lines, None, cx) });
                    items.push(Item::Block { label: "", words: "", body: self.agent_page_head_everyone(false) });
                }
                items.push(Item::Block { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: div().into_any_element() });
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
            items.push(Item::Block { label: "", words: "", body: self.agent_page_strip(&lines, Some(at), cx) });
            items.push(Item::Block { label: "", words: "", body: self.agent_page_head(row, stand, working, step, false, cx) });
        }
        // The list and the head are not in the body, so what a search for an agent, for how it stands or for what can be done with it finds is a block of no height at the top of the page.
        items.push(Item::Block { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: div().into_any_element() });
        // What is behind the fold of the page: the rows that the person changes rarely, and the frames of what the agent has and may do.
        let mut more: Vec<Item> = Vec::new();
        match stand {
            // Nothing of an agent that is not here is shown but how to get it, where its page is on the web and the program that runs it. That is three lines and no more, so there is no fold.
            Stand::NotInstalled => {
                items.push(self.agent_page_get(row, cx));
                items.push(self.agent_page_foot(row, window, cx));
                return items;
            }
            _ => {
                items.extend(self.agent_page_sign_in_says(row, stand, cx));
                items.extend(self.agent_page_update_says(row, stand, cx));
                if let Some(data) = data {
                    let (start, models) = self.agent_page_start_lines(row, data, window, cx);
                    items.push(self.frame_starts(start).unwrap_or_else(|| Self::agent_page_no_lines(FRAME_STARTS)));
                    items.push(self.frame_cursio(row, cx).unwrap_or_else(|| Self::agent_page_no_lines(FRAME_CURSIO)));
                    more.push(self.frame_files(data, models, cx).unwrap_or_else(|| Self::agent_page_no_lines(FRAME_FILES)));
                    more.push(self.frame_tools(row, data, window, cx));
                    more.push(self.frame_has(data, cx).unwrap_or_else(|| Self::agent_page_no_lines(FRAME_HAS)));
                    more.push(self.frame_allowed(data, cx).unwrap_or_else(|| Self::agent_page_no_lines(FRAME_ALLOWED)));
                    more.push(self.frame_sessions(data).unwrap_or_else(|| Self::agent_page_no_lines(FRAME_SESSIONS)));
                } else {
                    items.extend([FRAME_STARTS, FRAME_CURSIO].map(Self::agent_page_no_lines));
                    more.extend([FRAME_FILES, FRAME_TOOLS, FRAME_HAS, FRAME_ALLOWED, FRAME_SESSIONS].map(Self::agent_page_no_lines));
                }
            }
        }
        more.push(self.agent_page_foot(row, window, cx));
        items.push(self.advanced_titled(ADVANCED_AGENT, tr!("More"), tr!(AGENT_MORE_ABOUT), more, cx));
        items
    }

    /// A frame with nothing in it, as a block with no height: listed by its label and its words as the frame is, so that a search finds it at once, the table of the search says the same before the
    /// page has read the agent's files and after it, and an agent that has no row of a kind is not given an empty card.
    fn agent_page_no_lines((label, words): (&'static str, &'static str)) -> Item {
        Item::Block { label: tr!(label), words, body: div().into_any_element() }
    }

    /// A frame of a section: its name over a card of lines. The card is known to a script as `agent-page-frame-NAME`.
    fn agent_page_frame(&self, label: &'static str, words: &'static str, name: &'static str, lines: Vec<AnyElement>) -> Item {
        self.agent_page_frame_as(label.to_string(), label, words, name, lines)
    }

    /// A section of the fold of the page, More: a quiet caption over its lines, inside the card of the fold and not in a card of its own. The lines are known to a script as `agent-page-frame-NAME`.
    fn agent_page_frame_bare(&self, label: &'static str, words: &'static str, name: &'static str, lines: Vec<AnyElement>) -> Item {
        let theme = self.theme;
        let body = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(div().px(px(controls::MD)).text_size(px(11.5)).text_color(theme.text_faint).child(label))
            .child(named(div().w_full().flex().flex_col().children(lines), move || format!("agent-page-frame-{name}")));
        Item::Block { label, words, body: body.into_any_element() }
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

    /// One line of a frame: what it is, its value at the right where it has one, and under it a quiet line of what to do or of what is wrong.
    fn agent_page_line(&self, name: String, title: &'static str, value: Option<String>, says: Option<(String, Hsla)>) -> AnyElement {
        named(self.agent_page_line_div(&name, title, value, says), move || name).into_any_element()
    }

    /// The same, as the box that it is made of and not yet named, so that a line that takes a press can be given its id and its press (`has`).
    fn agent_page_line_div(&self, name: &str, title: &'static str, value: Option<String>, says: Option<(String, Hsla)>) -> Div {
        let theme = self.theme;
        let (value_name, says_name) = (format!("{name}-value"), format!("{name}-says"));
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(13.0)).text_color(theme.text).child(title))
                    .when_some(says, |words, (text, ink)| {
                        words.child(named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(ink).child(SharedString::from(text)), move || says_name))
                    }),
            )
            .when_some(value, |line, value| {
                line.child(named(div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(value)), move || value_name))
            })
    }

    /// The frame of how it starts: the rows of what a Thread of the agent is started with (Model, Effort, Mode) and the sentence of where a pick goes; for omp, the door to its own sheet. None for an
    /// agent that has none of these. The agent's file and its models are behind the fold (`frame_files`).
    fn frame_starts(&self, lines: Vec<AnyElement>) -> Option<Item> {
        (!lines.is_empty()).then(|| self.agent_page_frame(tr!(FRAME_STARTS.0), FRAME_STARTS.1, "starts", lines))
    }

    /// The section `Settings file and models` that stands behind the fold of the page: the agent's own settings file, with the button that opens it, and under it the id typed for a model that the list
    /// does not have and the models that the lists show (`models`).
    fn frame_files(&self, data: &Data, models: Vec<AnyElement>, cx: &mut Context<Self>) -> Option<Item> {
        let theme = self.theme;
        let mut lines: Vec<AnyElement> = Vec::new();
        if let Some(file) = &data.file {
            let (value, says, ink) = match &file.state {
                FileState::Found { .. } => (tr!("Found"), file.label.clone(), theme.text_dim),
                FileState::Missing => (tr!("Not there yet"), file.label.clone(), theme.text_faint),
                FileState::Unreadable(why) => (tr!("Unreadable"), format!("{} \u{b7} {why}", file.label), theme.warn),
            };
            // The file is opened as text, in the editor the Mac has for it, where it is there to be opened: for the keys that no row writes, and to mend one that cannot be read.
            let open = data.facts.as_ref().is_some_and(|facts| facts.can_open_file()).then(|| {
                let path = file.path.clone();
                named(
                    widgets::button("agent-page-open-file", tr!("Open file"), Kind::Quiet, theme)
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, _| crate::files::open(&path, crate::files::Open::Text))),
                    || "agent-page-open-file".to_string(),
                )
            });
            let line = self.agent_page_line_div("agent-page-file", tr!("Settings file"), Some(value.to_string()), Some((says, ink))).children(open.map(|button| div().flex_none().child(button)));
            lines.push(named(line, || "agent-page-file".to_string()).into_any_element());
        }
        lines.extend(models);
        (!lines.is_empty()).then(|| self.agent_page_frame_bare(tr!(FRAME_FILES.0), FRAME_FILES.1, "files", lines))
    }

    // ---- the states -----------------------------------------------------------------------------

    /// The door `Sign in`, which is in the same place on the page of every agent that is here and whose card has a line to sign in with (the old block was drawn only for an agent that had said it needed one,
    /// and a page that has no door for the sign-in sends a new person to look for it): where it goes and the line that signs in there, and, for an agent whose card has no command that says whether it is signed in, that
    /// Cursio cannot see that. The button is the head's own where the head has a `Sign in` (the agent said it needs one), and is not drawn twice; it opens the agent's own screen in a tab, as that one does, and
    /// Cursio reads nothing of what is typed there. None for a card that has no line.
    fn agent_page_sign_in_says(&self, row: &Listed<'_>, stand: Stand, cx: &mut Context<Self>) -> Option<Item> {
        let theme = self.theme;
        if row.agent.spec().sign_in.is_empty() {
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

    /// The foot of the fold of the page of an agent: what the card under its old row had at its end. Its homepage (the address is the tip of the button), `Show the command` with what runs the
    /// agent in a quiet block behind it, and the line `Program and flags` that says another program for it. The line about the agents on other computers is the same for each of them and is
    /// on the page for every agent (`everyone_items`).
    fn agent_page_foot(&self, row: &Listed<'_>, window: &Window, cx: &mut Context<Self>) -> Item {
        let (theme, entry) = (self.theme, row.entry);
        let mut buttons: Vec<AnyElement> = Vec::new();
        if !entry.homepage.is_empty() {
            let url = entry.homepage.clone();
            let mut button = widgets::button("agent-page-homepage", tr!("Open homepage"), Kind::Quiet, theme).on_click({
                let url = url.clone();
                cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&url))
            });
            // The address is where the button goes, said where it is pressed and not in a line of the page.
            button.interactivity().tooltip(widgets::tip_of(url, None, theme));
            buttons.push(named(button, || "agent-page-homepage".to_string()).into_any_element());
        }
        let open = self.catalogue.command;
        buttons.push(named(
            widgets::button("agent-page-command", if open { tr!("Hide the command") } else { tr!("Show the command") }, Kind::Quiet, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.catalogue_toggle_command(cx))),
            || "agent-page-command".to_string(),
        )
        .into_any_element());
        let who = self.catalogue.checked.get(&entry.id).and_then(|checked| checked.who.clone());
        let block = open.then(|| {
            let mut lines: Vec<AnyElement> = vec![self.catalogue_command(entry).into_any_element()];
            if !entry.notes.is_empty() {
                lines.push(self.card_line("agent-page-command-notes".to_string(), entry.notes.clone(), theme.text_dim, card::Fit::Wraps));
            }
            if entry.needs != entry.command.first().cloned().unwrap_or_default() {
                lines.push(self.card_line("agent-page-command-needs".to_string(), tr_f!("It needs {what} to be installed", what = entry.needs), theme.text_dim, card::Fit::Wraps));
            }
            if let Some(who) = who {
                lines.push(self.card_line("agent-page-command-who".to_string(), tr_f!("It calls itself {who}", who = who), theme.text_dim, card::Fit::Wraps));
            }
            self.card_block("agent-page-command-body".to_string(), lines)
        });
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .px(px(controls::MD))
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(div().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::SM)).children(buttons))
            .child(self.agent_page_program_line(row, window, cx))
            .children(block);
        Item::Block { label: tr!(FOOT.0), words: FOOT.1, body: body.into_any_element() }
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
        if stand != Stand::NotInstalled && !row.agent.spec().sign_in.is_empty() {
            if let Some((kind, said)) = self.agent_page_sign_in_first(row, stand) {
                out.push_str(&format!("    {}: {said}\n", kind.dump()));
            }
            out.push_str(&format!("    says: {}\n", Self::agent_page_sign_in_text(row.agent)));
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

/// Takes the list of agents to the row `at` that has just been picked, when the row lies above or below the view: to the row before it or after it (the first two rows, the one for every agent
/// and the first agent: to the top, where the space over the first row is), because `scroll_to_item` scrolls the least that shows a child whole and so leaves the row itself at the very
/// edge, under the fade that says the list goes on.
fn agent_follow(scroll: &ScrollHandle, at: usize) {
    let (view, moved) = (scroll.bounds(), scroll.offset().y);
    match scroll.bounds_for_item(at) {
        Some(row) if row.top() + moved < view.top() && at <= 1 => scroll.set_offset(Default::default()),
        Some(row) if row.top() + moved < view.top() => scroll.scroll_to_item(at - 1),
        Some(row) if row.bottom() + moved > view.bottom() => scroll.scroll_to_item((at + 1).min(scroll.children_count().saturating_sub(1))),
        _ => {}
    }
}
