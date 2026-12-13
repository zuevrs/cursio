//! The Customize view (`build172_customize_one_place`, C4): what the agents on this Mac have of skills, MCP servers, rules, commands, hooks,
//! subagents and plugins, in one place. Kinds first (the pills), and the agents as marks on each row; a press on a row opens the line of each
//! agent under it.
//!
//! It READS everywhere and WRITES through the doors that already exist, and no other: a skill or a server of the library is Given to an
//! agent or Taken back (the library's own dry run, then Apply: `library_chip`), a thing is Added to the library (`library_form`), Cursio's own
//! hooks and skill are set up on the Agents page, a hook that Codex skips is trusted (`trust`), and a server of an agent's own list is switched on or
//! off by the agent's own flag (`switch`). A rule, a subagent, a plugin, a hook of a person's own has `Open file` and nothing more. What it
//! draws is `customize::Customize`, read out of the window's way (`customize::policy`): the first open says `Loading`, a later one keeps the
//! list it had while it reads again.
//!
//! The words and probe names are the mock's of `research41_customize_one_place` (`customize-pill-KIND`, `customize-row-KIND-NAME`,
//! `customize-line-KIND-NAME-AGENT`, `customize-agent-KEY`, `customize-scope`, `customize-search`, `customize-door`).

use super::*;
use crate::chat_ui::agent_list::face_of;
use crate::customize::policy::{Job, Shelf, LOOK_EVERY};
use crate::customize::{self as data, Customize, Reading, Row as Thing, Scope, Source, World};
use crate::library::{self as store, Agent as Who, State as Has};
use crate::library_mcp::ServerSwitch;
use crate::vendors::customize::{Cell, Kind as Sort, Standing};
use crate::vendors::{VendorId, VendorSpec};
use gpui_kit::App;
use std::time::Instant;

mod empty;
pub(in crate::settings_ui) use empty::kind_line;
mod switch;
mod trust;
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
const FOOT: &str = tr_const!("Cursio changes an agent's own files only when you give a thing, take it back, switch one of an agent's servers on or off or tell Codex to trust a program. Everything else on this page is read, never changed.");
/// More words that find the page in the settings' own search.
const WORDS: &str = "customize skills mcp servers rules commands prompts prompt hooks subagents plugins agents claude codex cursor omp pi opencode gemini give take library";
/// The most rows of a pill that are drawn at once: a search or an agent narrows the rest, and a line under the list says so.
const MOST_ROWS: usize = 200;
/// The width under which a line of an agent says it in two or three words.
const NARROW: f32 = 600.0;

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
        self.customize.adding = false;
        self.customize.shelf.look_again();
        self.library_open(cx);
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
        } else if self.customize.adding {
            self.customize.adding = false;
        } else if self.customize.open.is_some() {
            self.customize.open = None;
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
                        out.push_str(&self.customize_trust_describe(&row.name));
                    }
                }
                let keys: Vec<&str> = list.here.iter().map(|id| id.spec().key).collect();
                out.push_str(&format!("  customize agents here: {}\n", keys.join(", ")));
                // What each pill lists is what the words in the search leave of it, as the list draws it.
                let query = state.search.read(cx).text().trim().to_string();
                for sort in Sort::ALL {
                    let rows = self.customize_things(list, sort, &query);
                    let names: Vec<String> = rows
                        .iter()
                        .map(|row| {
                            let marks: Vec<&str> = row.agents.iter().map(|id| id.spec().key).collect();
                            let scopes: Vec<&str> = row.scopes.iter().map(|scope| scope_key(*scope)).collect();
                            format!("{} [{}; {}]", row.name, scopes.join("+"), marks.join(","))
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
        items.push(Item::About(tr!(LEAD)));
        if self.customize.adding {
            items.push(Item::Block {
                label: tr!("Add to the library"),
                #[cfg(test)]
                words: "library add new form prompt skill server mcp folder command address",
                body: self.customize_form(window, cx).into_any_element(),
            });
        }
        let narrow = window.viewport_size().width < px(NARROW);
        items.push(Item::Card { label: tr!("Customize"), #[cfg(test)] words: WORDS, body: self.customize_body(narrow, window, cx).into_any_element() });
        items
    }

    /// The form that adds to the library, over the list, with the door to what the agents already have and a way to put it away.
    fn customize_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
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
            )
    }

    fn customize_body(&self, narrow: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let list = self.customize.shelf.list().cloned();
        let query = self.customize.search.read(cx).text().trim().to_string();
        let sort = self.customize.sort;
        let (here, sorts): (Vec<VendorId>, Vec<Sort>) = match &list {
            Some(list) => {
                let cards: Vec<&VendorSpec> = list.here.iter().map(|id| id.spec()).collect();
                (list.here.clone(), crate::vendors::customize::kinds_here(&cards))
            }
            None => (Vec::new(), Sort::ALL.to_vec()),
        };
        let sorts = if sorts.is_empty() { Sort::ALL.to_vec() } else { sorts };
        let rows: Vec<Thing<'_>> = list.as_ref().map(|list| self.customize_things(list, sort, &query)).unwrap_or_default();
        // An empty list carries the pill's door in its own block (a place has at most one action), so the row over it does not draw the door then.
        let carries = list.as_deref().is_some_and(|list| rows.is_empty() && self.customize_block_has_the_door(list, sort, &query));
        let top = self.customize_top(sort, carries, window, cx);
        let pills = self.customize_pills(&sorts, list.as_deref(), &query, cx);
        let agents = (here.len() > 1).then(|| self.customize_agents(&here, cx));
        let body = match &list {
            None => {
                // A read that stands still (a folder on a mount that does not answer) says so after a while and has `Try again`, which lets it go and asks once more.
                let again = || controls::Way::retry("customize-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.customize_again(cx)));
                let reading = controls::waiting_block(self.customize.slow.as_ref(), controls::Room::Page, tr!("Reading what your agents have\u{2026}"), again, &theme);
                div().w_full().py(px(controls::XL)).child(reading.named("customize-loading"))
            }
            Some(list) if rows.is_empty() => self.customize_empty(list, sort, &query, cx),
            Some(list) => self.customize_list(list, &rows, &here, narrow, window, cx),
        };
        div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .child(top)
            .child(pills)
            .children(agents)
            .child(controls::settings_card(&theme).child(body))
            .child(self.customize_foot(sort, !rows.is_empty(), cx))
            .when(self.customize.menu, |page| page.child(self.customize_scope_menu(cx)))
    }

    /// The rows of a pill that a person sees: the places that are ticked, the agent that is chosen, and what the search says.
    fn customize_things<'a>(&self, list: &'a Customize, sort: Sort, query: &str) -> Vec<Thing<'a>> {
        let (ticks, only) = (self.customize.ticks, self.customize.filter);
        list.rows_where(sort, |entry| ticks.has(entry.scope) && only.is_none_or(|agent| entry.readers.contains(&agent)))
            .into_iter()
            .filter(|row| said_in(&row.name, &row.about, query))
            .collect()
    }

    /// The search, the menu of places and the one door of the pill, in one row (the door is left out when the empty list under it carries it).
    fn customize_top(&self, sort: Sort, carries: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let focus = self.customize.search.read(cx).focus.clone();
        let state = if focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
        // The button that empties the search is there while it has words in it.
        let clear = (!self.customize.search.read(cx).text().is_empty()).then(|| {
            named(
                controls::small_button("customize-search-clear", assets::CLOSE, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.customize_search_clear(window, cx))),
                || "customize-search-clear".to_string(),
            )
        });
        let search = named(
            controls::field_well(&theme, state)
                .id("customize-search")
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                .child(div().flex_1().min_w_0().child(self.customize.search.clone()))
                .children(clear),
            || "customize-search".to_string(),
        );
        let scope = named(
            controls::chip("customize-scope", self.customize_places_words(), theme)
                .boxed(controls::CONTROL)
                .icon(assets::GLOBE)
                .chevron()
                .selected(self.customize.menu)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.customize.menu = !this.customize.menu;
                    cx.notify();
                })),
            || "customize-scope".to_string(),
        );
        let door = door_of(sort).filter(|_| !carries).map(|(label, door)| {
            named(
                widgets::button("customize-door", label, widgets::Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.customize_door_pressed(door, window, cx))),
                || "customize-door".to_string(),
            )
        });
        div().w_full().flex().items_center().gap(px(controls::SM)).child(search).child(scope).children(door)
    }

    /// What the chip of places says: all of them, the one that is left, or how many.
    fn customize_places_words(&self) -> SharedString {
        let ticks = self.customize.ticks;
        let in_a_project = self.front.is_some();
        if ticks.user && ticks.library && (ticks.project || !in_a_project) {
            return SharedString::from(tr!("All places"));
        }
        let mut named: Vec<String> = Vec::new();
        if ticks.user {
            named.push(tr!("User").to_string());
        }
        if ticks.project && in_a_project {
            named.push(self.customize_project_words());
        }
        if ticks.library {
            named.push(tr!("Library").to_string());
        }
        if ticks.built_in {
            named.push(tr!("Built-in").to_string());
        }
        match named.len() {
            0 => SharedString::from(tr!("No place")),
            1 => SharedString::from(named.remove(0)),
            more => SharedString::from(tr_f!("{more} places", more = more)),
        }
    }

    fn customize_project_words(&self) -> String {
        match &self.front {
            Some(front) => tr_f!("Project: {}", front.name),
            None => tr!("Project").to_string(),
        }
    }

    /// What the chip of places opens: where the things come from, each with a tick. It hangs under the chip, on top of the page.
    fn customize_scope_menu(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let ticks = self.customize.ticks;
        let mut lines: Vec<(Scope, String, &'static str)> = vec![(Scope::User, tr!("User").to_string(), tr!("your home folder"))];
        if self.front.is_some() {
            lines.push((Scope::Project, self.customize_project_words(), tr!("this folder")));
        }
        lines.push((Scope::Library, tr!("Library").to_string(), tr!("kept by Cursio")));
        lines.push((Scope::BuiltIn, tr!("Built-in").to_string(), tr!("put there by the agent")));
        let rows = lines.into_iter().map(|(scope, label, note)| {
            let id = format!("customize-scope-{}", scope_key(scope).to_lowercase().replace(' ', "-"));
            let on = ticks.has(scope);
            let row = div()
                .id(SharedString::from(id.clone()))
                .w_full()
                .h(px(controls::MENU_ROW))
                .px(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .cursor_pointer()
                .lit(&theme, Lit::Menu)
                .child(div().w(px(16.0)).flex_none().children(on.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text))))
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(label)))
                .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(note))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.customize.ticks.flip(scope);
                    this.customize.open = None;
                    cx.notify();
                }));
            named(row, move || id).into_any_element()
        });
        named(
            div()
                .absolute()
                .top(px(34.0))
                .right_0()
                .w(px(300.0))
                .p(px(controls::XS))
                .flex()
                .flex_col()
                .shaped(Form::Popup)
                .tone(&theme, Tone::Floating)
                .edge(&theme, Tone::Floating)
                .shadow(crate::design::shadow(&theme, Tone::Floating))
                .child(div().px(px(controls::SM)).h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(tr!("Show things from")))
                .children(rows),
            || "customize-scope-menu".to_string(),
        )
    }

    /// The pills of the kinds that an agent here has, each with how many things it holds. A kind that no agent here is read for has no number: a
    /// count of none would say that there is nothing, when Cursio has not looked.
    fn customize_pills(&self, sorts: &[Sort], list: Option<&Customize>, query: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div().w_full().flex().flex_wrap().gap(px(6.0)).children(sorts.iter().map(|&sort| {
            let id = format!("customize-pill-{}", sort.slug());
            let number = list
                .filter(|list| list.here.iter().any(|agent| agent.spec().customize.cell(sort).standing() == Standing::Reads))
                .map(|list| self.customize_things(list, sort, query).len())
                .filter(|number| *number > 0);
            let pill = controls::chip(SharedString::from(id.clone()), tr!(sort.title()), theme)
                .boxed(controls::CONTROL)
                .selected(self.customize.sort == sort)
                .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(number.map(|number| number.to_string()).unwrap_or_default()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.customize.sort = sort;
                    this.customize.open = None;
                    this.customize.menu = false;
                    cx.notify();
                }));
            named(pill, move || id).into_any_element()
        }))
    }

    /// The agents that are here as one row of choices: all of them, or one.
    fn customize_agents(&self, here: &[VendorId], cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let all = named(
            controls::segment("customize-agent-all", tr!("All agents"), self.customize.filter.is_none(), theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.customize.filter = None;
                this.customize.open = None;
                cx.notify();
            })),
            || "customize-agent-all".to_string(),
        );
        let marks = here.iter().map(|&agent| {
            let card = agent.spec();
            let id = format!("customize-agent-{}", card.key);
            let on = self.customize.filter == Some(agent);
            named(
                controls::segment(SharedString::from(id.clone()), "", on, theme)
                    .px(px(6.0))
                    .gap(px(6.0))
                    .child(mark(card, controls::SEGMENT_PILL - 4.0, theme))
                    .when(on, |segment| segment.child(div().text_size(px(12.5)).child(card.display_name)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.customize.filter = Some(agent);
                        this.customize.open = None;
                        cx.notify();
                    })),
                move || id,
            )
        });
        div().w_full().flex().child(controls::segmented(theme).child(all).children(marks))
    }

    /// The rows of the pill, each with its open line under it where a press opened it, and the quiet words of what Cursio does not read.
    fn customize_list(&self, list: &Customize, rows: &[Thing<'_>], here: &[VendorId], narrow: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let sort = self.customize.sort;
        let reading = self.stops.reading.get();
        // A list that has rows has nothing to say of being empty: what a reader was waiting to be told is let go.
        self.customize.quiet.settle(None, crate::widgets::now());
        let shown: Vec<&Thing<'_>> = rows.iter().take(MOST_ROWS).collect();
        // The rows are stops of the Tab key and the arrows, Home and End walk them; the one that the keyboard was last on is where the Tab key stops.
        let ids: Rc<Vec<String>> = Rc::new(shown.iter().map(|row| customize_row_id(row.kind, &row.name)).collect());
        if let Some(on) = ids.iter().position(|id| self.stop(id, cx).is_focused(window)) {
            self.customize.cursor.set(on);
        }
        let current = self.customize.cursor.get().min(shown.len().saturating_sub(1));
        let mut drawn: Vec<AnyElement> = Vec::new();
        for (ix, row) in shown.iter().enumerate() {
            let line = self.customize_row(row, here, Some((ids.clone(), ix == current)), reading, cx).into_any_element();
            let open = self.customize.open.as_ref().is_some_and(|(open_sort, name)| *open_sort == sort && *name == row.name);
            let detail = open.then(|| self.customize_detail(row, here, narrow, cx).into_any_element());
            if reading {
                // The row and the line that it opened are one item of the list.
                let both = div().w_full().flex_none().flex().flex_col().child(line).children(detail).into_any_element();
                drawn.push(reader::item(both, ("customize-item", ix), ix, shown.len()));
            } else {
                drawn.push(line);
                drawn.extend(detail);
            }
        }
        let cut = (rows.len() > MOST_ROWS).then(|| tr_f!("Showing the first {MOST_ROWS} of {}. Search to narrow them.", rows.len(), MOST_ROWS = MOST_ROWS));
        let notes: Vec<String> = list
            .notes
            .iter()
            .filter(|note| note.kind == sort && self.customize.filter.is_none_or(|agent| note.agent == Some(agent)))
            .map(|note| note.text.clone())
            .collect();
        let quiet = |text: String| div().px(px(controls::MD)).pt(px(controls::XS)).pb(px(controls::SM)).text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(text));
        let words = div()
            .w_full()
            .flex()
            .flex_col()
            .children(drawn)
            .children(cut.map(quiet))
            .children(notes.into_iter().map(quiet))
            .children(self.customize_unread(list, sort).map(quiet));
        // To a reader the rows, and the words under them, are one list that the pill names.
        if reading { div().w_full().child(reader::list(words.into_any_element(), "customize-list", things(sort))) } else { words }
    }

    /// The words about agents whose files of this kind Cursio does not read yet: said under the list, so that a list that is short for want of
    /// reading is not taken for the whole.
    fn customize_unread(&self, list: &Customize, sort: Sort) -> Option<String> {
        let names: Vec<&str> = list
            .here
            .iter()
            .filter(|agent| self.customize.filter.is_none_or(|only| only == **agent))
            .map(|agent| agent.spec())
            .filter(|card| card.customize.cell(sort).standing() == Standing::DoesNotRead)
            .map(|card| card.display_name)
            .collect();
        (!names.is_empty()).then(|| tr_f!("Cursio does not read the {} of {} yet.", things(sort), join_names(&names)))
    }

    /// The words of a row: its name, where it is kept, and what it says of itself.
    fn customize_words(&self, row: &Thing<'_>) -> Div {
        let theme = self.theme;
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(div().min_w_0().truncate().text_size(px(controls::SETTING_TITLE)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(row.name.clone())))
                    .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(self.customize_from(row)))),
            )
            .when(!row.about.is_empty(), |words| {
                words.child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(row.about.clone())))
            })
    }

    /// What a row is called to a reader: its name, where it is kept and what it says of itself, and with more than one agent here, which of them have it (the marks at the end of the sighted row).
    fn customize_spoken(&self, row: &Thing<'_>, here: &[VendorId]) -> String {
        let mut parts = vec![row.name.clone(), self.customize_from(row), row.about.clone()];
        if here.len() > 1 && self.customize.filter.is_none() && !row.agents.is_empty() {
            let names: Vec<&str> = row.agents.iter().map(|agent| agent.spec().display_name).collect();
            parts.push(tr_f!("for {agents}", agents = join_names(&names)));
        }
        parts.retain(|part| !part.trim().is_empty());
        parts.join(", ")
    }

    /// Where a thing is kept, as a person says it.
    fn customize_from(&self, row: &Thing<'_>) -> String {
        match row.source {
            Source::Cursio => return "Cursio".to_string(),
            Source::Plugin => return tr!("Plugin").to_string(),
            Source::Library | Source::Own => {}
        }
        let words: Vec<String> = row
            .scopes
            .iter()
            .map(|scope| match scope {
                Scope::Project => self.customize_project_words(),
                other => scope_word(*other).to_string(),
            })
            .collect();
        words.join(", ")
    }

    /// One row: the words, and at the right the marks of the agents that have it (with one agent picked, the link to that agent's own screen where it manages the kind). A press opens it under itself.
    fn customize_row(&self, row: &Thing<'_>, here: &[VendorId], list: Option<(Rc<Vec<String>>, bool)>, reading: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let sort = row.kind;
        let id = customize_row_id(sort, &row.name);
        let open = self.customize.open.as_ref().is_some_and(|(open_sort, name)| *open_sort == sort && *name == row.name);
        let name = row.name.clone();
        // The marks say which agents have it: with ONE agent, or with the list already narrowed to one, they would say nothing.
        let cross = here.len() > 1 && self.customize.filter.is_none() && !row.agents.is_empty();
        let ours = matches!(row.source, Source::Cursio | Source::Library);
        let quiet = if row.agents.is_empty() {
            if ours { tr!("not given yet") } else { tr!("no agent reads it") }
        } else if ours {
            tr!("linked by Cursio")
        } else {
            tr!("its own file")
        };
        // With ONE agent picked (or one on the computer) the marks say nothing, and the room goes to the link that the agent's own screen is for: `Manage with /mcp` starts the agent where it
        // manages this kind, so that a person who wants to turn one of its servers off does not open the row first. The opened row has the same link on the line of the agent, so it is not drawn twice.
        let only = self.customize.filter.or_else(|| (here.len() == 1).then(|| here[0]));
        let manage = only
            .filter(|_| !open)
            .and_then(|agent| manage_word(agent, sort, &row.source, row.agents.contains(&agent)).map(|word| self.customize_manage(agent.spec(), word, &id, cx)));
        let linked = manage.is_some();
        // A server that one agent alone has, and that the agent's file can switch, ends in its switch; the open row has it on the agent's line instead, so it is not drawn twice.
        let flip = (!open).then(|| self.customize_row_switch(row, &id, cx)).flatten();
        let marks = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.0))
            .children(manage)
            .children(cross.then(|| div().flex().items_center().gap(px(4.0)).children(row.agents.iter().map(|agent| mark(agent.spec(), 18.0, theme)))))
            .children((!cross && !linked && flip.is_none()).then(|| div().text_size(px(12.0)).text_color(theme.text_faint).child(quiet)))
            .children(flip)
            .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_faint));
        let press = self.press_area().id(SharedString::from(id.clone())).child(self.customize_words(row)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            let now = (sort, name.clone());
            this.customize.open = if this.customize.open.as_ref() == Some(&now) { None } else { Some(now) };
            this.customize.menu = false;
            cx.notify();
        }));
        // The press is a stop of the Tab key and of the arrows (`row_stop_in`), so that a hand that stays on the keyboard can open a row; to a reader it is a button that says what the row is.
        let press = self.row_stop_in(press, &id, list, cx);
        let press = named(press, {
            let id = id.clone();
            move || id
        });
        let press = if reading { reader::pressed(press, self.customize_spoken(row, here), open) } else { press.into_any_element() };
        self.list_row_to_press().child(press).child(div().flex_none().flex().items_center().child(marks))
    }

    /// The row of one thing opened: each agent that is here, how it stands with it, and what a press does.
    fn customize_detail(&self, row: &Thing<'_>, here: &[VendorId], narrow: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let sort = row.kind;
        let from_library = row.source == Source::Library;
        let cursio = row.source == Source::Cursio;
        let lines: Vec<Div> = here.iter().map(|&agent| {
            let card = agent.spec();
            let cell = card.customize.cell(sort);
            let has = row.agents.contains(&agent);
            // The two sentences that a narrow line keeps whole (`short_words` knows them by their first words in English): known here by the cell they come from, which is the same in every language.
            let whole = matches!(cell, Cell::Not(_) | Cell::Unknown);
            let own = row.entries.iter().find(|entry| entry.agent == Some(agent) && entry.reading != Reading::Read);
            let (words, action): (String, Option<(&'static str, Has)>) = match cell {
                Cell::Not(_) => (tr_f!("has no {}", tr!(sort.noun())), None),
                Cell::Unknown => (tr_f!("Cursio does not read its {}", things(sort)), None),
                Cell::Has(_) if cursio => match sort {
                    Sort::Servers => ((if has { tr!("has Cursio's tools") } else { tr!("does not have them") }).to_string(), None),
                    _ => {
                        let state = row.entries.iter().find(|entry| entry.agent == Some(agent)).map(|entry| entry.note.clone()).filter(|note| !note.is_empty());
                        (state.unwrap_or_else(|| (if has { tr!("set up") } else { tr!("not set up") }).to_string()), None)
                    }
                },
                Cell::Has(_) if from_library && matches!(sort, Sort::Skills | Sort::Servers) => match Who::try_from(agent).ok().and_then(|who| self.library_state_of(if sort == Sort::Skills { store::Kind::Skill } else { store::Kind::Server }, &row.name, who)) {
                    Some(Has::Installed) => (tr_f!("a link Cursio made in its {}", tr!(sort.noun())), Some((tr!("Take"), Has::Installed))),
                    Some(Has::Not) => (tr!("not given").to_string(), Some((tr!("Give"), Has::Not))),
                    Some(Has::Different(_)) => (tr_f!("has its own with that name, in its {}", tr!(sort.noun())), None),
                    None if has => (tr_f!("a link Cursio made in its {}", tr!(sort.noun())), None),
                    None => (tr!("not given").to_string(), None),
                },
                Cell::Has(_) if has => (tr_f!("its own, in its {}", tr!(sort.noun())), None),
                Cell::Has(_) => (tr!("does not have it").to_string(), None),
            };
            let words = match own {
                Some(entry) => match &entry.reading {
                    Reading::Unreadable(why) => tr_f!("{words}, but it {why}", words = words, why = why),
                    Reading::Read => words,
                },
                None => words,
            };
            let words = if narrow && !whole { short_words(&words, has, from_library || cursio) } else { words };
            let line_id = format!("customize-line-{}-{}-{}", sort.slug(), crate::probe::slug(&row.name, || "thing".to_string()), card.key);
            let name = row.name.clone();
            // Where the agent manages this kind on its own screen and this row is its own, or Cursio does not read this kind of it at all, a link starts the agent there (`own_screen`): the agent's screen does
            // what Cursio only reads, and is where the kind is when Cursio cannot say.
            let manage = manage_word(agent, sort, &row.source, has).map(|word| self.customize_manage(card, word, &line_id, cx));
            // The agent's own flag for the server, where its file has one: the entry that can be switched (the person's file) before one that cannot (the project's). It is the last thing of the line,
            // so that the switches of the lines stand in one column whatever words stand before them.
            let flag = row.entries.iter().filter(|entry| entry.agent == Some(agent)).max_by_key(|entry| (entry.switch.state().is_some(), entry.switch != ServerSwitch::None));
            let flip = flag.filter(|_| sort == Sort::Servers).and_then(|entry| self.customize_server_switch(agent, &row.name, entry.switch, entry.file.as_deref(), &line_id, cx));
            let button = action.map(|(label, state)| {
                let id = format!("{line_id}-do");
                let name = name.clone();
                named(
                    widgets::button(SharedString::from(id.clone()), label, widgets::Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Ok(who) = Who::try_from(agent) {
                            let kind = if sort == Sort::Servers { store::Kind::Server } else { store::Kind::Skill };
                            this.library_chip(kind, &name, who, &state, cx);
                        }
                    })),
                    move || id,
                )
            });
            named(
                div()
                .w_full()
                .h(px(32.0))
                .px(px(controls::MD))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .child(
                    div()
                        .w(px(if narrow { 96.0 } else { 120.0 }))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        .child(mark(card, 18.0, theme))
                        .child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(if cell.may_have() { theme.text } else { theme.text_faint }).child(card.chip_label)),
                )
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(if has { theme.text_dim } else { theme.text_faint }).child(SharedString::from(words)))
                .child(div().min_w(px(64.0)).flex_none().flex().items_center().justify_end().gap(px(controls::XS)).children(manage).children(button).children(flip)),
                move || line_id,
            )
        }).collect();
        let file = row.entries.iter().find_map(|entry| entry.file.clone());
        let open_file = file.map(|path| self.customize_action("customize-open-file", tr!("Open file"), cx, move |_, _, cx| cx.emit(SettingsEvent::OpenPath(path.clone()))));
        let remove = (from_library && matches!(sort, Sort::Skills | Sort::Servers | Sort::Commands)).then(|| {
            let kind = match sort {
                Sort::Skills => store::Kind::Skill,
                Sort::Servers => store::Kind::Server,
                _ => store::Kind::Prompt,
            };
            self.library_remove_button(kind, &row.name, cx)
        });
        let door: Option<(&'static str, &'static str, Go)> = match (sort, cursio) {
            (Sort::Servers, true) => Some(("customize-open-tools", tr!("Open Tools"), Go::Tools)),
            (Sort::Hooks | Sort::Skills, true) => Some(("customize-set-up", tr!("Set up agents"), Go::Teach)),
            _ => None,
        };
        // The programs of this event that Codex skips until it is told to trust them, each with its command and a Trust.
        let trust = self.customize_trust_card(row, cx);
        let foot = div()
            .w_full()
            .px(px(controls::SM))
            .py(px(controls::XS))
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .children(open_file)
            .children(remove)
            .children(door.map(|(id, label, go)| self.customize_action(id, label, cx, move |this, window, cx| this.customize_go(go, window, cx))));
        named(
            div()
                .w_full()
                .mb(px(controls::SM))
                .px(px(controls::XS))
                .child(div().w_full().py(px(controls::XS)).shaped(Form::Card).tone(&theme, Tone::Well).children(lines).children(trust).child(foot)),
            || "customize-detail".to_string(),
        )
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
        let mut button = widgets::button(SharedString::from(id.clone()), label, kind, self.theme)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::TypeInNewTab(line.clone()))));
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

    /// The words under the list: the one rule of what Cursio writes, and where these files are when the tab is on another computer.
    fn customize_foot(&self, sort: Sort, has_rows: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // Cursio's own plugins are not an agent's: they have a page of their own in the settings, and the Plugins pill says where.
        let plugins = (sort == Sort::Plugins)
            .then(|| self.customize_action("customize-plugins-link", tr!("Cursio's own plugins are in Settings"), cx, |this, window, cx| this.customize_go(Go::Plugins, window, cx)));
        let computer = self.customize.computer.as_ref().map(|name| tr_f!("These are {}'s files, not {name}'s.", crate::this_computer::in_a_sentence(), name = name));
        div()
            .w_full()
            .px(px(controls::MD))
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .children(plugins)
            // What the kind is, where it lives and who made it: said once for a list that has rows (an empty list says it in its own block).
            .children(kind_line(sort).filter(|_| has_rows).map(|line| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(line), || "customize-kind-line".to_string())))
            .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(tr!(FOOT)))
            .children(computer.map(|line| named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_faint).child(SharedString::from(line)), || "customize-computer".to_string())))
    }
}

/// Whether what was typed in the search of the page is in the name of a row or in what it says of itself, in any case and whatever form the letters are kept in (`fold::lower`, as the other
/// searches of the window fold). Nothing typed is every row.
fn said_in(name: &str, about: &str, typed: &str) -> bool {
    let typed = crate::fold::lower(typed.trim());
    typed.is_empty() || crate::fold::lower(name).contains(&typed) || crate::fold::lower(about).contains(&typed)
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

/// The line of an agent in a window under 600 points: two or three words. The two sentences that stay whole are told by their first words in English, which is what
/// the tests of this function hold to; the page itself no longer asks it about them (`customize_detail` knows them by their cell, in any language).
fn short_words(words: &str, has: bool, ours: bool) -> String {
    if words.starts_with("has no") || words.starts_with("Cursio does not read") {
        return words.to_string();
    }
    match (has, ours) {
        (true, true) => tr!("linked by Cursio"),
        (true, false) => tr!("its own"),
        (false, true) => tr!("not given"),
        (false, false) => "",
    }
    .to_string()
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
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
