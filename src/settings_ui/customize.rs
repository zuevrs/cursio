//! The Customize view (`build172_customize_one_place`, C4): what the agents on this Mac have of skills, MCP servers, rules, commands, hooks, subagents and plugins, in one place.
//! A strip that stands still says how many agents are here and how many things each kind and each agent holds (`strip.rs`); under it the list of the kind, with the agents that read each thing as
//! marks (`rows.rs`), and beside it the thing that was pressed, with each agent in the group it is in and the one button that goes with that (`detail.rs`). A window with no room for both has the
//! list or the open thing, one at a time, with a way back. What a thing says of an agent is worked out apart from the drawing (`facts.rs`).
//!
//! It READS everywhere and WRITES through the doors that already exist, and no other: a skill or a server of the library is Given to an
//! agent or Taken back (the library's own dry run, then Apply: `library_chip`), a thing is Added to the library (`library_form`), Cursio's own
//! hooks and skill are set up on the Agents page, a hook that Codex skips is trusted (`trust`), and a server of an agent's own list is switched on or
//! off by the agent's own flag (`switch`). A rule, a subagent, a plugin, a hook of a person's own has `Open file` and nothing more. What it
//! draws is `customize::Customize`, read out of the window's way (`customize::policy`): the first open says `Loading`, a later one keeps the
//! list it had while it reads again.
//!
//! The probe names are the mock's of `research41_customize_one_place` (`customize-pill-KIND`, `customize-row-KIND-NAME`,
//! `customize-line-KIND-NAME-AGENT`, `customize-agent-KEY`, `customize-scope`, `customize-search`, `customize-door`).

use super::*;
use crate::chat_ui::agent_list::face_of;
use crate::customize::policy::{Job, Shelf, LOOK_EVERY};
use crate::customize::{self as data, Customize, Reading, Row as Thing, Scope, Source, World};
use crate::library::{self as store, Agent as Who, State as Has};
use crate::library_mcp::ServerSwitch;
use crate::vendors::customize::{Cell, Kind as Sort, Standing};
use crate::vendors::{VendorId, VendorSpec};
use gpui_kit::{App, Pixels, Point};
use std::time::Instant;

mod detail;
mod empty;
pub(in crate::settings_ui) use empty::kind_line;
mod facts;
mod pills;
mod rows;
mod strip;
mod switch;
mod trust;
use facts::Look;
#[cfg(all(test, feature = "offscreen"))]
mod sheet_tests;
#[cfg(all(test, feature = "offscreen"))]
mod reader_tests;
// A rule is read in the window by the `Open file` of its row (build195, h1).
#[cfg(all(test, feature = "offscreen"))]
mod read_tests;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use tests::Stand;
use crate::design::{Form, Lit, Shaped};

/// What the page says of itself, at its head.
const LEAD: &str = tr_const!("What your agents can use, in one place.");
/// The one rule of what Cursio writes, under the list.
const FOOT: &str = tr_const!("Cursio changes an agent's files only when you ask; the rest is read, never changed");
/// More words that find the page in the settings' own search.
const WORDS: &str = "customize skills mcp servers rules commands prompts prompt hooks subagents plugins agents claude codex cursor omp pi opencode gemini give take library";
/// The most rows of a pill that are drawn at once: a search or an agent narrows the rest, and a line under the list says so.
const MOST_ROWS: usize = 200;
/// The least that the page is high in a window that leaves it less: the strip and a few rows.
const MOST_LOW: f32 = 300.0;
/// The least that the list is wide where the open thing stands beside it: a name, a line under it and the marks of the agents, with room to read them.
const LIST_LEAST: f32 = 340.0;

/// What a pill's one button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Door {
    AddSkill,
    AddServer,
    AddPrompt,
    OpenFolder,
    SetUp,
}

/// A page of the settings that a row of Cursio's own points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Go {
    Tools,
    Teach,
    Plugins,
}

/// The one door of a pill: its words, and what it does. Rules have the folder, hooks have the page that sets Cursio's own up, and the two
/// kinds that an agent keeps for itself have none.
pub(super) fn door_of(sort: Sort) -> Option<(&'static str, Door)> {
    match sort {
        Sort::Skills => Some((tr!("Add skill"), Door::AddSkill)),
        Sort::Servers => Some((tr!("Add server"), Door::AddServer)),
        Sort::Rules => Some((tr!("Open folder"), Door::OpenFolder)),
        Sort::Commands => Some((tr!("Add prompt"), Door::AddPrompt)),
        Sort::Hooks => Some((tr!("Set up agents"), Door::SetUp)),
        Sort::Subagents | Sort::Plugins => None,
    }
}

/// What a kind is called in a sentence about many of them. Each name is a text of its own, so that a language that bends the noun says it in the
/// form its four sentences take (`No {} match`, `Cursio does not read the {} of {} yet`, `Cursio does not read its {}`): the plural that names them, as a list does.
pub(super) fn things(sort: Sort) -> &'static str {
    match sort {
        Sort::Skills => tr!("skills"),
        Sort::Servers => tr!("MCP servers"),
        Sort::Rules => tr!("rules"),
        Sort::Commands => tr!("commands"),
        Sort::Hooks => tr!("hooks"),
        Sort::Subagents => tr!("subagents"),
        Sort::Plugins => tr!("plugins"),
    }
}

/// What a row of a pill is called to the scripts, and to the keyboard: the name of the stop that its press is.
fn customize_row_id(sort: Sort, name: &str) -> String {
    format!("customize-row-{}-{}", sort.slug(), crate::probe::slug(name, || "thing".to_string()))
}

/// The names of the stops of a list of rows, one for each row and no two alike. A name is kept to its letters and digits for the stop (`customize_row_id`), so two things can come out as one
/// (`my_tool` and `my-tool`, or two names that have no letter of the alphabet in them), and a keyboard that walks the list by the names of its stops cannot pass the first of two stops that
/// are called the same. The first keeps its name, and each next one that would repeat a name takes a number after it.
fn customize_row_ids<'a>(rows: impl IntoIterator<Item = (Sort, &'a str)>) -> Vec<String> {
    let mut taken = std::collections::HashSet::new();
    rows.into_iter()
        .map(|(sort, name)| {
            let first = customize_row_id(sort, name);
            let mut id = first.clone();
            let mut number = 2;
            while !taken.insert(id.clone()) {
                id = format!("{first}-{number}");
                number += 1;
            }
            id
        })
        .collect()
}

/// Names in a sentence: `A`, `A and B`, `A, B and C`.
pub(super) fn join_names(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first @ .., last] => tr_f!("{} and {last}", first.join(", "), last = last),
    }
}

/// Which places the list shows things from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ticks {
    pub user: bool,
    pub project: bool,
    pub library: bool,
    pub built_in: bool,
}

impl Ticks {
    /// A first open: what a person made and what Cursio keeps, and not what an agent ships with.
    pub(super) const FIRST: Ticks = Ticks { user: true, project: true, library: true, built_in: false };

    pub(super) fn has(self, scope: Scope) -> bool {
        match scope {
            Scope::User => self.user,
            Scope::Project => self.project,
            Scope::Library => self.library,
            Scope::BuiltIn => self.built_in,
        }
    }

    fn flip(&mut self, scope: Scope) {
        let slot = match scope {
            Scope::User => &mut self.user,
            Scope::Project => &mut self.project,
            Scope::Library => &mut self.library,
            Scope::BuiltIn => &mut self.built_in,
        };
        *slot = !*slot;
    }
}

/// What narrowed a list when it was last drawn: its kind, its agent, its places and what was typed.
type NarrowedBy = (Sort, Option<VendorId>, Ticks, String);

/// What the view remembers between frames.
pub(super) struct CustomizePage {
    /// What was read, and when to read again (`customize::policy`).
    shelf: Shelf,
    task: Option<gpui_kit::Task<()>>,
    /// How long the read that is out has been out: a read that never ends says so after a while and has `Try again` (`controls::SlowWatch`).
    slow: Option<crate::controls::SlowWatch>,
    /// The timer that wakes the view to look at the files again while it is drawn.
    tick: Option<gpui_kit::Task<()>>,
    sort: Sort,
    /// The agent the list is narrowed to.
    filter: Option<VendorId>,
    ticks: Ticks,
    /// Whether the menu of places is open.
    menu: bool,
    /// Where the list of agents was opened from, in a window that has no room for a chip for each (`customize_agent_chip`).
    agent_menu: Option<Point<Pixels>>,
    /// The one row of the strip that goes sideways (the tabs and the agents), the kind and the agent that were chosen when it was last brought to the pill that is lit, and the place of the pill
    /// that it is still to be brought to (`pills.rs`).
    pills: ScrollHandle,
    pills_for: std::cell::Cell<Option<(Sort, Option<VendorId>)>>,
    pills_want: std::cell::Cell<Option<usize>>,
    /// The scroll of the list, and of the open thing beside it: each pane keeps its own.
    list_scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    /// What narrowed the list when it was last drawn: a list that is narrowed to something else starts at its top.
    narrowed_by: std::cell::RefCell<Option<NarrowedBy>>,
    search: Entity<Field>,
    _typing: Subscription,
    /// The row that is open: its kind and its name.
    open: Option<(Sort, String)>,
    /// A door that adds to the library was pressed: its form is drawn over the list.
    adding: bool,
    /// The Computer that the front tab runs on, when it is not this Mac: the files here are not its.
    computer: Option<String>,
    /// What the last Trust of a hook that Codex skips said, and whether it is a fault (`customize/trust.rs`); let go when the page is opened.
    trust_said: Option<(String, bool)>,
    /// The press of Trust while its write is under way.
    trust_task: Option<gpui_kit::Task<()>>,
    /// What a reader has been told of an empty list, and since when it has stood so (`reader::Quiet`).
    quiet: reader::Quiet,
    /// The row of the list that the keyboard was last on: the one stop of the Tab key in it.
    cursor: std::cell::Cell<usize>,
}

#[cfg(test)]
thread_local! {
    /// Where a window test looks: its own home, never the person's.
    static TEST_WORLD: std::cell::RefCell<Option<World>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(super) fn set_test_world(world: Option<World>) {
    TEST_WORLD.with(|slot| *slot.borrow_mut() = world);
}

impl CustomizePage {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> CustomizePage {
        let search = cx.new(|cx| Field::new(tr!("Search skills, servers, rules\u{2026}"), theme, 13.0, window, cx));
        let typing = cx.subscribe(&search, |_, _, _: &FieldEvent, cx| cx.notify());
        CustomizePage {
            shelf: Shelf::new(),
            task: None,
            slow: None,
            tick: None,
            sort: Sort::Skills,
            filter: None,
            ticks: Ticks::FIRST,
            menu: false,
            agent_menu: None,
            pills: ScrollHandle::new(),
            pills_for: std::cell::Cell::new(None),
            pills_want: std::cell::Cell::new(None),
            list_scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            narrowed_by: std::cell::RefCell::new(None),
            search,
            _typing: typing,
            open: None,
            adding: false,
            computer: None,
            trust_said: None,
            trust_task: None,
            quiet: reader::Quiet::default(),
            cursor: std::cell::Cell::new(0),
        }
    }

    pub(super) fn field(&self) -> &Entity<Field> {
        &self.search
    }
}

impl SettingsView {
    // ---- reading ------------------------------------------------------------------------------------------------------------

    /// Asked once for every frame that is drawn: starts the thread that reads, or looks, when the policy says so, and sets the timer that wakes
    /// the view for the next look. Nothing here opens a file.
    pub(super) fn customize_prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::Customize {
            return;
        }
        if let Some(job) = self.customize.shelf.due(Instant::now(), window.is_window_active()) {
            self.customize_start(job, cx);
        }
        if self.customize.tick.is_none() {
            self.customize.tick = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOOK_EVERY).await;
                let _ = this.update(cx, |this, cx| {
                    this.customize.tick = None;
                    cx.notify();
                });
            }));
        }
    }

    /// Where to look: the front tab's folder where it has a project, the person's own home, library and agents.
    fn customize_world(&self) -> World {
        #[cfg(test)]
        if let Some(world) = TEST_WORLD.with(|slot| slot.borrow().clone()) {
            return world;
        }
        World::current(self.front.as_ref().map(|front| front.root.clone()))
    }

    fn customize_start(&mut self, job: Job, cx: &mut Context<Self>) {
        let world = self.customize_world();
        let held = self.customize.shelf.list().cloned();
        self.customize.slow = Some(crate::controls::SlowWatch::begin(cx));
        self.customize.task = Some(cx.spawn(async move |this, cx| {
            // Off the window's thread, as a folder that may not answer is read (`read_later`): a disk that stands still holds this read and nothing else.
            let read = crate::read_later::off_the_window(cx.background_executor(), move || match (job, held) {
                (Job::Look, Some(held)) if !held.is_stale(&world) => None,
                _ => Some(data::read(&world)),
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.customize.task = None;
                this.customize.slow = None;
                if this.customize.shelf.done(read) {
                    cx.notify();
                }
            });
        }));
    }

    /// The button of a read that takes too long: the read that stands still is let go of, so that what it finds lands on nothing, and the next frame reads once more.
    pub(super) fn customize_again(&mut self, cx: &mut Context<Self>) {
        self.customize.task = None;
        self.customize.slow = None;
        self.customize.shelf.let_go();
        cx.notify();
    }

    /// The view changed an agent's files, or the library, itself: the list is read again at the next frame, whatever the stamp says.
    pub(super) fn customize_changed(&mut self) {
        self.customize.shelf.changed_by_us();
    }

    /// What the form added is in the library: the form is put away, and the list shows the new thing when it is read.
    pub(super) fn customize_form_done(&mut self) {
        self.customize.adding = false;
    }

    /// The page is opened: what was said is let go, and the files are looked at again (the list of the last time stays until they are).
    pub(super) fn customize_open(&mut self, cx: &mut Context<Self>) {
        self.customize.open = None;
        self.customize.trust_said = None;
        self.customize.menu = false;
        self.customize.agent_menu = None;
        self.customize.adding = false;
        self.customize.shelf.look_again();
        self.library_open(cx);
    }

    /// What was open is put away, and with it the change that was asked for it: a dry run, or the word of what was done, belongs to the thing it was about.
    pub(super) fn customize_open_none(&mut self, cx: &mut Context<Self>) {
        self.customize.open = None;
        self.library_let_go(cx);
    }

    /// The page opened on a pill, narrowed to an agent where one is asked for (`Customize...` of the agent's sheet, the palette).
    pub fn customize_show(&mut self, sort: Option<&str>, agent: Option<&str>, cx: &mut Context<Self>) {
        if let Some(sort) = sort.and_then(Sort::from_slug) {
            self.customize.sort = sort;
        }
        self.customize.filter = agent.and_then(crate::vendors::by_key);
        self.customize.open = None;
        cx.notify();
    }

    /// A `cursio://` link that carries an MCP server (`deeplink`): the form that adds one is drawn and holds what the link said, and nothing is added. The keyboard goes to the
    /// search of the sheet and not to a line of the form, so that a Return that was already on its way does not add what the person has not read yet.
    pub fn fill_server_form(&mut self, name: &str, first: &str, second: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.customize_door_pressed(Door::AddServer, window, cx);
        for (field, text) in self.library.fields().into_iter().zip([name, first, second]) {
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.type_text(text, window, cx);
            });
        }
        self.take_keyboard(window, cx);
    }

    /// The Computer that the front tab runs on, which the window gives when it opens the page: the files drawn are this Mac's.
    pub fn customize_set_computer(&mut self, computer: Option<String>, cx: &mut Context<Self>) {
        self.customize.computer = computer;
        cx.notify();
    }

    // ---- keys ---------------------------------------------------------------------------------------------------------------

    /// Whether the keyboard is in the search of the page.
    pub(super) fn customize_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.page == Page::Customize && self.customize.search.read(cx).focus.is_focused(window)
    }

    /// Where the keyboard is when it is in the search of the page.
    pub(super) fn customize_search_focus(&self, cx: &App) -> FocusHandle {
        self.customize.search.read(cx).focus.clone()
    }

    /// Types into the search of the page, as an input method would. The sheet draws none of the settings' own (`SettingsView::type_search`
    /// sends what is typed for "the search" here), so a script has a way to the one field of the sheet that is for looking.
    pub(super) fn customize_type_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.customize.search.clone();
        field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// The button in the search of the page: the words go, so the whole list is back, and the keyboard stays in the field for the next ones.
    fn customize_search_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.customize.search.clone();
        field.update(cx, |field, cx| field.clear(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// Escape on the page puts away what is nearest first: the words in the search, the menu of places, the form, the open row. False when
    /// there is nothing of the page to put away, and the settings are for it: also with the keyboard in the empty search, where the sheet
    /// opens it (fix269), so that ONE Escape puts the sheet away, as it does from the settings' own search while that is empty.
    pub(super) fn customize_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.page != Page::Customize {
            return false;
        }
        let search = self.customize.search.clone();
        if !search.read(cx).text().is_empty() {
            search.update(cx, |field, cx| field.clear(window, cx));
        } else if self.customize.menu {
            self.customize.menu = false;
        } else if self.customize.agent_menu.is_some() {
            self.customize.agent_menu = None;
        } else if self.customize.adding {
            self.customize.adding = false;
        } else if self.customize.open.is_some() {
            self.customize_open_none(cx);
        } else {
            return false;
        }
        cx.notify();
        true
    }

    // ---- what a press does ----------------------------------------------------------------------------------------------------

    fn customize_door_pressed(&mut self, door: Door, window: &mut Window, cx: &mut Context<Self>) {
        match door {
            Door::AddSkill | Door::AddServer | Door::AddPrompt => {
                let kind = match door {
                    Door::AddSkill => store::Kind::Skill,
                    Door::AddServer => store::Kind::Server,
                    _ => store::Kind::Prompt,
                };
                self.customize.adding = true;
                self.customize.menu = false;
                // The form stands at the top of the list: nothing open hides it, and the list is looked at from its top.
                self.customize_open_none(cx);
                self.customize.list_scroll.set_offset(point(px(0.0), px(0.0)));
                self.library_start(kind, window, cx);
            }
            Door::OpenFolder => {
                let folder = self.front.as_ref().map(|front| front.root.clone()).or_else(crate::procinfo::home);
                if let Some(folder) = folder {
                    cx.emit(SettingsEvent::OpenPath(folder));
                }
            }
            Door::SetUp => self.customize_go(Go::Teach, window, cx),
        }
        cx.notify();
    }

    /// A row of Cursio's own points to the page that already does what it says.
    fn customize_go(&mut self, go: Go, window: &mut Window, cx: &mut Context<Self>) {
        // In the sheet there is no page to go to: the window puts it away and opens the settings there.
        if self.sheet {
            cx.emit(SettingsEvent::Show(match go {
                Go::Tools => Place::Tools,
                Go::Teach => Place::Teach,
                Go::Plugins => Place::Plugins,
            }));
            return;
        }
        match go {
            Go::Tools => self.go(Page::Tools, window, cx),
            Go::Teach => self.show_teach(window, cx),
            Go::Plugins => self.show_plugins(window, cx),
        }
    }

    // ---- what is drawn --------------------------------------------------------------------------------------------------------

    pub(super) fn customize_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        vec![(tr!("Customize"), String::new(), WORDS, None)]
    }

    /// What the page says, for tests and scripts.
    pub(super) fn customize_describe(&self, cx: &App) -> String {
        if self.page != Page::Customize {
            return String::new();
        }
        let state = &self.customize;
        let mut out = String::new();
        if self.sheet {
            out.push_str("  customize sheet: yes\n");
        }
        out.push_str(&format!("  customize pill: {}\n", state.sort.slug()));
        out.push_str(&format!("  customize kind: {}\n", kind_line(state.sort).unwrap_or_default()));
        out.push_str(&format!(
            "  customize agent: {}\n",
            state.filter.map(|id| id.spec().key).unwrap_or("all")
        ));
        out.push_str(&format!(
            "  customize places: user {}, project {}, library {}, built in {}\n",
            state.ticks.user, state.ticks.project, state.ticks.library, state.ticks.built_in
        ));
        out.push_str(&format!("  customize search: {:?}\n", state.search.read(cx).text()));
        out.push_str(&format!("  customize menu: {}, form: {}\n", if state.menu { "open" } else { "shut" }, if state.adding { "open" } else { "shut" }));
        if let Some((sort, name)) = &state.open {
            out.push_str(&format!("  customize open: {} {name}\n", sort.slug()));
        }
        match state.shelf.list() {
            None => out.push_str("  customize: loading\n"),
            Some(list) => {
                // What the open row has a link for: the agents that manage it on their own screens, and the word to type there.
                if let Some((sort, name)) = &state.open {
                    let query = state.search.read(cx).text().trim().to_string();
                    let rows = self.customize_things(list, *sort, &query);
                    if let Some(row) = rows.iter().find(|row| row.name == *name) {
                        let links: Vec<String> = list
                            .here
                            .iter()
                            .filter_map(|&agent| manage_word(agent, *sort, &row.source, row.agents.contains(&agent)).map(|word| format!("{} {word}", agent.spec().key)))
                            .collect();
                        out.push_str(&format!("  customize manage: {}\n", if links.is_empty() { "none".to_string() } else { links.join(", ") }));
                        // What the library found where an agent has a thing of this name that is not its own, as the open row says it under that agent's line.
                        for &agent in &list.here {
                            if let Some(why) = self.customize_conflict_why(row, agent) {
                                out.push_str(&format!("  customize found: {} {why}\n", agent.spec().key));
                            }
                        }
                        out.push_str(&self.customize_trust_describe(&row.name));
                    }
                }
                let keys: Vec<&str> = list.here.iter().map(|id| id.spec().key).collect();
                out.push_str(&format!("  customize agents here: {}\n", keys.join(", ")));
                // What each chip of an agent carries for the open kind, as the strip draws it (`facts::Look::agent_count`).
                let look = self.customize_look(cx);
                let counts: Vec<String> = list
                    .here
                    .iter()
                    .map(|agent| format!("{} {}", agent.spec().key, look.agent_count(list, state.sort, *agent).map_or("-".to_string(), |count| count.to_string())))
                    .collect();
                out.push_str(&format!("  customize agent counts: all {}, {}\n", look.rows_for(list, state.sort, None).len(), counts.join(", ")));
                // What each pill lists is what the words in the search leave of it, as the list draws it.
                let query = state.search.read(cx).text().trim().to_string();
                for sort in Sort::ALL {
                    let rows = self.customize_things(list, sort, &query);
                    let names: Vec<String> = rows
                        .iter()
                        .map(|row| {
                            let marks: Vec<&str> = row.agents.iter().map(|id| id.spec().key).collect();
                            let scopes: Vec<&str> = row.scopes.iter().map(|scope| scope_key(*scope)).collect();
                            let wrong = facts::fault_of(&self.customize_lines(row, &list.here), row).map_or_else(String::new, |fault| format!(" !{}", fault.word()));
                            format!("{} [{}; {}]{wrong}", row.name, scopes.join("+"), marks.join(","))
                        })
                        .collect();
                    out.push_str(&format!("  customize {}: {} ({})\n", sort.slug(), rows.len(), names.join(" | ")));
                    if let Some(unread) = self.customize_unread(list, sort) {
                        out.push_str(&format!("  customize unread {}: {unread}\n", sort.slug()));
                    }
                }
                if self.customize_things(list, state.sort, &query).is_empty() {
                    let (title, about) = self.customize_empty_words(list, state.sort, &query);
                    let line = if about.is_empty() { title } else { format!("{title} | {about}") };
                    out.push_str(&format!("  customize empty: {line}\n"));
                }
            }
        }
        out
    }

    pub(super) fn customize_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = self.library_look_items(cx);
        items.push(Item::Card { label: tr!("Customize"), #[cfg(test)] words: WORDS, body: self.customize_page(window, cx).into_any_element() });
        items
    }

    /// The form that adds to the library, at the top of the list and scrolling with it, with the door to what the agents already have and a way to put it away. The strip and the open thing keep their
    /// places while it is there.
    fn customize_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(controls::MD))
                    .p(px(controls::MD))
                    .child(self.library_form(window, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(controls::SM))
                            .child(self.library_import_block(cx))
                            .child(named(
                                widgets::button("customize-form-close", tr!("Close"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.customize.adding = false;
                                    cx.notify();
                                })),
                                || "customize-form-close".to_string(),
                            )),
                    ),
            )
            .child(crate::design::divider(&theme, Tone::Card))
    }

    /// What narrows the list now: the places that are ticked, the agent that is chosen and the words in the search.
    fn customize_look(&self, cx: &App) -> Look {
        Look { ticks: self.customize.ticks, only: self.customize.filter, query: self.customize.search.read(cx).text().trim().to_string() }
    }

    /// The page: the strip that stands still, and under it the list and the open thing side by side, each scrolling by itself, in the room that the sheet leaves. A window under `NARROW` points
    /// has one of the two at a time: the list, or the thing that a press on it opened, with a way back.
    fn customize_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        let (across, down) = (f32::from(viewport.width), f32::from(viewport.height));
        let shape = if self.sheet { card_shape(across, down) } else { window_shape(across, down) };
        // Two panes need the room of both: a list that is not made too narrow to read, and the open thing. The page of the settings is a column of at most `calm::PAGE_MOST`, so it has one pane at a time.
        let column = if self.sheet { shape.across - 2.0 * controls::XL } else { page_room(across, shape.narrow) };
        let narrow = column < LIST_LEAST + controls::MD + detail::DETAIL_W;
        let list = self.customize.shelf.list().cloned();
        let look = self.customize_look(cx);
        let sort = self.customize.sort;
        let (here, sorts): (Vec<VendorId>, Vec<Sort>) = match &list {
            Some(list) => {
                let cards: Vec<&VendorSpec> = list.here.iter().map(|id| id.spec()).collect();
                (list.here.clone(), crate::vendors::customize::kinds_here(&cards))
            }
            None => (Vec::new(), Sort::ALL.to_vec()),
        };
        let sorts = if sorts.is_empty() { Sort::ALL.to_vec() } else { sorts };
        let rows: Vec<Thing<'_>> = list.as_ref().map(|list| self.customize_faults_first(look.rows(list, sort), &here)).unwrap_or_default();
        // A list that is narrowed to something else is looked at from its top, and not from where the last one was scrolled to.
        let narrowed = (sort, self.customize.filter, self.customize.ticks, look.query.clone());
        if self.customize.narrowed_by.borrow().as_ref() != Some(&narrowed) {
            self.customize.list_scroll.set_offset(point(px(0.0), px(0.0)));
            *self.customize.narrowed_by.borrow_mut() = Some(narrowed);
        }
        // An empty list carries the tab's door in its own block (a place has at most one action), so the row over it does not draw the door then.
        let carries = list.as_deref().is_some_and(|list| rows.is_empty() && self.customize_block_has_the_door(list, sort, &look.query));
        let strip = self.customize_strip(list.as_deref(), &look, &sorts, narrow, carries, window, cx);
        let open = self.customize.open.as_ref().and_then(|(open_sort, name)| rows.iter().find(|row| *open_sort == sort && row.name == *name));
        let change = self.customize_change_card(cx);
        let form = self.customize.adding.then(|| self.customize_form(window, cx));
        let panes = match &list {
            None => {
                // A read that stands still (a folder on a mount that does not answer) says so after a while and has `Try again`, which lets it go and asks once more.
                let again = || controls::Way::retry("customize-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.customize_again(cx)));
                let reading = controls::waiting_block(self.customize.slow.as_ref(), controls::Room::Page, tr!("Reading what your agents have\u{2026}"), again, &theme);
                let body = div().w_full().children(form).child(div().w_full().py(px(controls::XL)).child(reading.named("customize-loading")));
                self.customize_pane("customize-list-scroll", &self.customize.list_scroll, body, None)
            }
            Some(list) if rows.is_empty() => {
                let body = div().w_full().children(form).children(change).child(self.customize_empty(list, sort, &look.query, cx)).child(self.customize_foot(sort, false, cx));
                self.customize_pane("customize-list-scroll", &self.customize.list_scroll, body, None)
            }
            Some(list) => {
                let rows_list = |change: Option<AnyElement>, form: Option<Div>, this: &Self, cx: &mut Context<Self>| {
                    let words = div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .children(form)
                        .children(change.map(|card| div().w_full().px(px(controls::SM)).py(px(controls::SM)).child(card)))
                        .child(this.customize_list(list, &rows, &here, narrow, window, cx));
                    this.customize_pane("customize-list-scroll", &this.customize.list_scroll, words.child(this.customize_foot(sort, true, cx)), None)
                };
                if narrow {
                    match open {
                        Some(row) => {
                            let (detail, foot) = self.customize_detail(row, &here, true, change, cx);
                            self.customize_pane("customize-detail-scroll", &self.customize.detail_scroll, detail, foot)
                        }
                        None => rows_list(change, form, self, cx),
                    }
                } else {
                    let list_pane = rows_list(None, form, self, cx);
                    let (place, foot) = match open {
                        Some(row) => self.customize_detail(row, &here, false, change, cx),
                        None => (self.customize_guide(&rows, &here, change, cx), None),
                    };
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .gap(px(controls::MD))
                        .child(list_pane)
                        .child(self.customize_pane("customize-detail-scroll", &self.customize.detail_scroll, place, foot).flex_none().w(px(detail::DETAIL_W)))
                }
            }
        };
        let room = rhythm::page_room(shape.card, if !self.sheet && shape.narrow { rhythm::NARROW_STRIP } else { 0.0 }, shape.head).max(MOST_LOW);
        div()
            .relative()
            .w_full()
            .h(px(room))
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .child(strip)
            .child(div().w_full().flex_1().min_h_0().flex().child(panes))
            .when(self.customize.menu, |page| page.child(self.customize_scope_menu(cx)))
            .children(self.customize.agent_menu.map(|at| self.customize_agent_menu(&here, list.as_deref(), &look, at, cx)))
    }

    /// A card of the page that scrolls by itself: what it holds, and the scroll that it keeps, which has its bar at the card's edge. A foot, where there is one, stands under the scroll.
    fn customize_pane(&self, id: &'static str, handle: &ScrollHandle, content: impl IntoElement, foot: Option<Div>) -> Div {
        let theme = self.theme;
        let pane = controls::settings_card(&theme)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(widgets::scrolling(div().id(id).track_scroll(handle).flex_1().min_h_0().overflow_y_scroll().child(content), handle))
            .children(foot);
        named(pane, || id.to_string())
    }

    /// The rows of a kind that a person sees: the places that are ticked, the agent that is chosen, and what the search says.
    fn customize_things<'a>(&self, list: &'a Customize, sort: Sort, query: &str) -> Vec<Thing<'a>> {
        let rows = Look { ticks: self.customize.ticks, only: self.customize.filter, query: query.to_string() }.rows(list, sort);
        self.customize_faults_first(rows, &list.here)
    }

    /// `Manage with WORD` on the line of an agent that manages this kind on its own screen: a new tab starts the agent, with Return left to the person, and the button says which word of its screen to
    /// type there. The sheet is put away by the window, which brings the tab forward.
    pub(in crate::settings_ui) fn customize_manage(&self, card: &'static VendorSpec, word: &'static str, line_id: &str, cx: &mut Context<Self>) -> AnyElement {
        self.customize_manage_as(card, word, line_id, widgets::Kind::Quiet, cx)
    }

    /// The same button of a kind the caller says: the page of an agent ends a row with a toned button, as the other pages of Settings do, so that its box ends where the other controls of the rows end.
    pub(in crate::settings_ui) fn customize_manage_as(&self, card: &'static VendorSpec, word: &'static str, line_id: &str, kind: widgets::Kind, cx: &mut Context<Self>) -> AnyElement {
        self.own_screen_door(card, word, format!("{line_id}-manage"), tr_f!("Manage with {word}", word = word), kind, cx)
    }

    /// A button that starts the agent in a new tab, with Return left to the person, and says which word to type there: the way to what only an agent's own screen does (`vendors::own_screen`),
    /// as `Manage with /mcp` is and `Look with /usage` is. `typed` is the word with its slash, `label` what the button says, and `id` its name for a script.
    pub(in crate::settings_ui) fn own_screen_door(&self, card: &'static VendorSpec, typed: &str, id: String, label: String, kind: widgets::Kind, cx: &mut Context<Self>) -> AnyElement {
        let line = card.tui_binary.to_string();
        // The press is the button's alone: where it stands at the end of a row, the row does not open under it.
        let mut button = widgets::button(SharedString::from(id.clone()), label, kind, self.theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            cx.emit(SettingsEvent::TypeInNewTab(line.clone()));
        }));
        // What it starts and what to do there is said where it is pressed.
        button.interactivity().tooltip(widgets::tip_with(tr_f!("Starts {agent} in a new tab", agent = card.display_name), tr_f!("Press Return there, then type {word}", word = typed), self.theme));
        named(button, move || id).into_any_element()
    }

    /// A quiet button of the open row that does something with the view.
    fn customize_action(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
        what: impl Fn(&mut SettingsView, &mut Window, &mut Context<SettingsView>) + 'static,
    ) -> AnyElement {
        named(
            widgets::button(id, label, widgets::Kind::Quiet, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| what(this, window, cx))),
            move || id.to_string(),
        )
        .into_any_element()
    }
}

/// Whether what was typed in the search of the page is in the name of a row or in what it says of itself, in any case and whatever form the letters are kept in (`fold::lower`, as the other
/// searches of the window fold). Nothing typed is every row. The same keys on the other layout count too (`ыкс` is `src`: `fuzzy::other_layout`), for a person who forgot which one was on.
fn said_in(name: &str, about: &str, typed: &str) -> bool {
    let (name, about) = (crate::fold::lower(name), crate::fold::lower(about));
    let said = |typed: &str| {
        let typed = crate::fold::lower(typed.trim());
        typed.is_empty() || name.contains(&typed) || about.contains(&typed)
    };
    said(typed) || crate::fuzzy::other_layout(typed).is_some_and(|other| said(&other))
}

/// The mark of an agent, as the rail has it.
fn mark(card: &VendorSpec, size: f32, theme: Theme) -> Div {
    widgets::brand_tile(size, crate::mark::auto_rgb(card.key), face_of(card.key), None, theme)
}

/// A place as a script and the dump know it, and as the id of its row in the menu is made: the English word, whatever language the window speaks (`scope_word` is the one a person reads).
fn scope_key(scope: Scope) -> &'static str {
    match scope {
        Scope::User => tr_const!("User"),
        Scope::Project => tr_const!("Project"),
        Scope::Library => tr_const!("Library"),
        Scope::BuiltIn => tr_const!("Built-in"),
    }
}

/// A place as a person says it.
pub(super) fn scope_word(scope: Scope) -> &'static str {
    tr!(scope_key(scope))
}

/// The word of an agent's own screen that manages `sort` where the agent has this row of it (`vendors::own_screen`): none where the agent answers the word as words in a Thread, where its
/// screen was not read, and where the row is not the agent's.
fn screen_word_for(agent: VendorId, sort: Sort, has: bool) -> Option<&'static str> {
    has.then(|| agent.spec().own_screen.manages(sort).on_screen()).flatten()
}

/// The word of an agent's own screen that the line of that agent under a row ends in a link for: the agent's own row (`screen_word_for`), or any row where Cursio does not read this kind of the
/// agent, so that its own screen is where the kind is and the line does not end in the sentence that says Cursio cannot say.
fn manage_word(agent: VendorId, sort: Sort, source: &Source, has: bool) -> Option<&'static str> {
    let card = agent.spec();
    if matches!(card.customize.cell(sort), Cell::Unknown) {
        return card.own_screen.manages(sort).on_screen();
    }
    screen_word_for(agent, sort, is_the_agents_own(source, has))
}

/// Whether a row is the agent's own, so that the agent's own screen can manage it: the agent has it, and it is neither Cursio's (its server, its hooks) nor a thing of the library given to the agent,
/// which Cursio takes back itself.
fn is_the_agents_own(source: &Source, has: bool) -> bool {
    has && !matches!(source, Source::Cursio | Source::Library)
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
// The list and the open thing beside it.
#[cfg(all(test, feature = "offscreen"))]
mod panes_tests;
// The button that empties the search of the page.
#[cfg(all(test, feature = "offscreen"))]
mod search_clear_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(all(test, feature = "offscreen"))]
mod link_form_tests;
// `Manage with WORD` on the line of an agent that manages a kind on its own screen.
#[cfg(all(test, feature = "offscreen"))]
mod manage_tests;
// The same link on the closed row, with one agent picked.
#[cfg(all(test, feature = "offscreen"))]
mod manage_row_tests;
// The card of the hooks that Codex skips, in the open row of their event.
#[cfg(test)]
mod trust_tests;
#[cfg(all(test, feature = "offscreen"))]
mod trust_window_tests;
// The switch of a server of an agent's own list, on its line and at the end of its closed row.
#[cfg(all(test, feature = "offscreen"))]
mod switch_tests;
// The line that says what a kind of thing is, where it lives and who made it.
#[cfg(all(test, feature = "offscreen"))]
mod kind_line_tests;
// A read of the page that never ends says so after a while, and Try again reads it once more.
#[cfg(all(test, feature = "offscreen"))]
mod stalled_tests;
// What is a conflict and what is only a name kept twice: the same fact in the whole list and in one narrowed to an agent, first in the list, with the library's words under it.
#[cfg(all(test, feature = "offscreen"))]
mod conflict_tests;
