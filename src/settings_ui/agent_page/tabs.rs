//! The four tabs of the page of the agents (`agent_card::Tab`): the row of tabs, what each tab draws, and the table of what a search finds on each.
//!
//! Connections is the list of the agents and what each needs, with the agent a new Thread starts with and, behind a fold, what is rarely changed. Agent settings is the card of the selected one. Thread is
//! what holds for the Threads of every agent, in three groups: the Composer, the Reading and the Sessions. Workers & access is what agents may start and do, for all of them first and for each of them last.
//! One agent stays selected (`AgentPage::picked`) across the four, in a search that goes to a row of one of them and in the doors of a Thread, so that going to Thread and back never loses it.
//!
//! The tabs are drawn from the same state and a tab keeps nothing of its own but what is typed in a field of it (which `clear_agent_texts` puts away when the agent changes), so a tab that is left and
//! come back to is as it was. Nothing here reads a file, runs a program or asks a vendor: a tab says what the page already knows and a press goes to the door that always did the work.

use super::super::more as page_more;
use super::*;
use crate::settings_ui::agent_card::{self, Connection, Look, Tab};
use crate::settings_ui::tab_strip::{Strip, StripTab};

/// The groups of the tab Thread, and the groups of the tab Workers & access.
const COMPOSER: &str = tr_const!("Composer");
const READING: &str = tr_const!("Reading");
const SESSIONS: &str = tr_const!("Sessions");
const ACCESS: &str = tr_const!("Access");
const WORKERS: &str = tr_const!("Workers");
const INSTRUCTIONS: &str = tr_const!("Instructions");
const HISTORY: &str = tr_const!("History");

/// The card of what each agent does of its own on the tab Workers & access, under its heading: its label and what a search finds it by.
pub(in crate::settings_ui) const PER_AGENT: &str = tr_const!("Per agent");
pub(in crate::settings_ui) const PER_AGENT_WORDS: &str = "per agent own settings override overrides each tools level restart open effective same as all agents differs";

/// The door of the card of one agent to Customize: its title, the line under it and what a search finds it by.
pub(in crate::settings_ui) const CUSTOMIZE_AGENT: &str = tr_const!("Customize agent");
const CUSTOMIZE_AGENT_ABOUT: &str = tr_const!("Skills, MCP, rules and more, for this agent only");
pub(in crate::settings_ui) const CUSTOMIZE_AGENT_WORDS: &str = "customize agent skills servers mcp rules commands hooks subagents plugins add";

/// What each tab says under the row of tabs about whom its rows are for (the tab of an agent says it in `agent_tab_scope`). The Connections tab says nothing: the list is every agent, one line each.
const SCOPE_THREAD: &str = tr_const!("For every Thread, whichever agent runs it.");
const SCOPE_WORKERS: &str = tr_const!("Defaults apply to all agents.");

/// A line of the table of the search: the title, what it says under it, its words and the fold that holds it.
pub(in crate::settings_ui) type Hit = (&'static str, String, &'static str, Option<&'static str>);

impl SettingsView {
    // ---- which tab stands -----------------------------------------------------------------------

    /// The tab that is drawn: the one that was asked for, and Connections where it was the card of an agent and none can be shown (no agent of the list is picked, or the list is not in).
    pub(super) fn agent_tab_shown(&self, lines: &[Listed<'_>]) -> Tab {
        match self.catalogue.agent_page.tab {
            Tab::Agent if self.agent_page_at(lines).is_none() => Tab::Connections,
            tab => tab,
        }
    }

    /// The agent that the tab Agent settings is about when none is asked for: the one that stays selected, else the one shown last, else the agent of the Thread that the window was opened from, else
    /// the first that is here, else the first of the list. Only an agent of the list can be the one.
    fn agent_to_show(&self) -> Option<VendorId> {
        let lines = self.agent_page_lines();
        let page = &self.catalogue.agent_page;
        let listed = |vendor: &VendorId| lines.iter().any(|row| row.agent.id() == *vendor);
        let thread = page.thread.as_ref().map(|(vendor, _)| *vendor);
        let here = lines.iter().find(|row| self.row_stand(row.entry, &row.state, &row.line) != Stand::NotInstalled).map(|row| row.agent.id());
        page.picked
            .filter(listed)
            .or(page.last.filter(listed))
            .or(thread.filter(listed))
            .or(here)
            .or_else(|| lines.first().map(|row| row.agent.id()))
            .or_else(|| welcome::Agent::all().first().map(|agent| agent.id()))
    }

    /// Whether a row of the tab that stands may differ by project (`project_scope`): the agent that a new Thread starts with is on Connections and the checkpoints are on Workers & access. Thread and the
    /// card of an agent have none, so the choice of the project is not drawn over them.
    pub(in crate::settings_ui) fn agent_page_scoped(&self) -> bool {
        matches!(self.catalogue.agent_page.tab, Tab::Connections | Tab::Workers)
    }

    /// Takes the page to `tab`, with `agent` selected where one is named (the selection stays where it is where none is). The tab is drawn from its top, and what a search lit on the tab that was left is left
    /// behind (`lit_row_moved`). Where the selected agent changes, what belongs to the agent that was (the fields typed in, the words of its last press, what was read of it) is let go of, so that the card of
    /// the next never shows a word of the last: the read of the new one is asked for at once and stands where it is told (`agent_page_data` keeps it for the agent that asked).
    pub(in crate::settings_ui) fn agent_page_show(&mut self, tab: Tab, agent: Option<VendorId>, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_page_go(tab, agent, false, window, cx);
    }

    /// The same, for a door that is a new look (`show_agent`): the files of the agent are read again where it was selected already, and the page is taken to its top whether or not anything moved.
    pub(in crate::settings_ui) fn agent_page_go(&mut self, tab: Tab, agent: Option<VendorId>, fresh: bool, window: &mut Window, cx: &mut Context<Self>) {
        let agent = match (agent, tab) {
            (Some(agent), _) => Some(agent),
            (None, Tab::Agent) => self.agent_to_show(),
            (None, _) => self.catalogue.agent_page.picked,
        };
        let page = &self.catalogue.agent_page;
        let (tab_moved, agent_moved) = (page.tab != tab, page.picked != agent);
        if !fresh && !tab_moved && !agent_moved {
            return;
        }
        {
            let page = &mut self.catalogue.agent_page;
            page.tab = tab;
            page.picked = agent;
            page.last = agent.or(page.last);
        }
        if agent_moved || fresh {
            self.agent_more_shows_what_is_set(agent);
            self.clear_agent_texts(window, cx);
            self.catalogue.agent_page.said.clear();
            self.catalogue.copied = None;
        }
        // A question about an account that was picked is for the card it was asked on: another agent or another tab takes it back, and the account stays as it was.
        if agent_moved || tab_moved || fresh {
            self.catalogue.accounts.switching = None;
        }
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        // A row that a search went to is left behind: the words of this tab are no reason to take the page back to it (`lit_row_moved`).
        self.flash = None;
        if tab == Tab::Agent || agent_moved || fresh {
            self.agent_page_ask(cx);
        }
        // The accounts of the agent are read when its card opens and again while it stays open, and let go of when the card is left.
        self.sync_accounts_polling(cx);
        cx.notify();
    }

    // ---- the row of tabs ------------------------------------------------------------------------

    /// The row of tabs as the page draws it: under the head, over the choice of project and outside the scroller. It stays where it is while a long tab is read to its end, so another tab is one press
    /// away from anywhere on the page, and it does not move when the choice of project comes or goes under it (that choice is drawn on two of the four tabs).
    pub(in crate::settings_ui) fn agents_tab_strip(&self, extra: f32, cx: &mut Context<Self>) -> AnyElement {
        let lines = self.agent_page_lines();
        let shown = self.agent_tab_shown(&lines);
        let bar = self.agents_tab_bar(shown, &lines, cx);
        div().flex_none().px(px(controls::XL + extra)).child(bar).into_any_element()
    }

    /// The row of tabs over every tab: the strip of underlined tabs that the Terminal and Tools pages have (`tab_strip`), one stop of the Tab key (the arrows go round, Home and End go to the ends,
    /// `keys::choice_key`), and on the tab of an agent the choice of the agent beside it, so that another is reached without going back to the list. Where the column is narrow the choice goes under
    /// the tabs.
    fn agents_tab_bar(&self, shown: Tab, lines: &[Listed<'_>], cx: &mut Context<Self>) -> AnyElement {
        let chosen = Tab::ALL.iter().position(|tab| *tab == shown).unwrap_or(0);
        let tabs = Tab::ALL.iter().map(|tab| StripTab { title: SharedString::from(tab.title()), probe: format!("agents-tab-{}", tab.word()) }).collect();
        let strip = Strip { list: "agents-tab-list", stop: "agents-tabs", tabs, open: chosen };
        let which = (shown == Tab::Agent).then(|| self.agent_page_at(lines)).flatten().map(|at| self.agent_switch(lines, at, cx));
        let stop = self.tab_strip(
            strip,
            which,
            |this, at, window, cx| {
                let Some(tab) = Tab::ALL.get(at).copied() else { return };
                this.agent_page_show(tab, None, window, cx);
            },
            move |this, event, window, cx| {
                // The choice of the agent stands in the strip's row: a key that is its own (it is a stop of its own) is not the strip's.
                if !this.stop("agents-tabs", cx).is_focused(window) {
                    return false;
                }
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen, Tab::ALL.len(), event.is_held) else { return false };
                if let Some(to) = Tab::ALL.get(to).copied().filter(|to| *to != shown) {
                    this.agent_page_show(to, None, window, cx);
                }
                true
            },
            cx,
        );
        let body = div().w_full().max_w(px(COLUMN_MOST)).flex_none().pb(px(controls::MD)).child(stop.w_full());
        named(body, || "agents-tab-bar".to_string()).into_any_element()
    }

    /// The choice of the agent that the tab Agent settings is about: the agents of the list, in its order, the one selected lit. A pick selects that agent and stays on the tab.
    fn agent_switch(&self, lines: &[Listed<'_>], at: usize, cx: &mut Context<Self>) -> AnyElement {
        let labels: Vec<SharedString> = lines.iter().map(|row| SharedString::from(row.agent.title())).collect();
        let vendors: Vec<VendorId> = lines.iter().map(|row| row.agent.id()).collect();
        let this = cx.entity();
        let on_pick = move |to: usize, window: &mut Window, cx: &mut gpui_kit::App| {
            if to == at {
                return;
            }
            if let Some(vendor) = vendors.get(to).copied() {
                this.update(cx, |this, cx| this.agent_page_show(Tab::Agent, Some(vendor), window, cx));
            }
        };
        let select = controls::select("agents-switch", labels, Some(at), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop("agents-switch", cx));
        named(div().flex_none().child(select), || "agents-switch".to_string()).into_any_element()
    }

    /// A line under the row of tabs that says whom the rows of the tab are for, quiet, in the width of the column.
    fn tab_scope_line(&self, name: &'static str, text: String) -> Item {
        let theme = self.theme;
        let line = div().w_full().max_w(px(COLUMN_MOST)).flex_none().pb(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text));
        Item::Block { label: "", #[cfg(test)] words: "", body: named(line, move || name.to_string()).into_any_element() }
    }

    // ---- Connections ------------------------------------------------------------------------------

    /// The tab Connections: what stands over the list (how many agents stand each way, and how old the look at this computer is, with the press that looks again), the list, the agent that a new Thread
    /// starts with and what an agent's own `Update` does, and under them, behind a fold, what is rarely changed. Nothing is asked of any agent while this is drawn.
    pub(super) fn connections_items(&self, lines: &[Listed<'_>], window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        if lines.is_empty() {
            // No agent of the first screen is in the catalogue at all (a catalogue that could not be read): the page says so, and the rest stands as it does with agents.
            items.push(Item::Block { label: tr!(AGENT_LIST), #[cfg(test)] words: AGENT_LIST_WORDS, body: self.agent_page_none() });
        } else {
            items.push(self.connections_summary(lines, cx));
            items.push(self.agent_list(lines, window, cx));
        }
        let every = vec![self.default_agent_row(cx), self.connections_update_return_row(cx)];
        items.extend(self.calm_group(calm::Group { title: everyone::EVERYONE }, every));
        items.push(self.connections_more(window, cx));
        items
    }

    /// Counts and filtering use the same snapshot as the tiles.
    fn connections_summary(&self, lines: &[Listed<'_>], cx: &mut Context<Self>) -> Item {
        use agent_card::Filter;
        let theme = self.theme;
        let selected = self.catalogue.agent_page.filter;
        let counts = agent_card::counted(lines.iter().map(|row| self.tile_connection(row)));
        let choose = |view: &mut Self, filter, cx: &mut Context<Self>| {
            view.catalogue.agent_page.filter = filter;
            view.catalogue.agent_page.hide_missing = false;
            cx.notify();
        };
        let mut track = controls::segmented(theme);
        for filter in Filter::ALL {
            let id = match filter {
                Filter::All => "agents-filter-all",
                Filter::Ready => "agents-filter-ready",
                Filter::Action => "agents-filter-action",
            };
            let mut segment = controls::segment(id, filter.label(), selected == filter, theme)
                .px(px(controls::SM))
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| choose(view, filter, cx)));
            let mut details = Vec::new();
            for (kind, count) in Connection::ALL.into_iter().zip(counts) {
                if count == 0 || !filter.includes(kind) { continue }
                details.push(format!("{} {count}", kind.title()));
                if filter != Filter::All || kind == Connection::Looking {
                    segment = named(segment, move || format!("agents-count-{}", kind.word()));
                }
            }
            if !details.is_empty() {
                segment.interactivity().tooltip(widgets::tip_with(filter.label().to_string(), details.join(" · "), theme));
            }
            track = track.child(named(segment, move || id.to_string()));
        }
        let current = Filter::ALL.iter().position(|filter| *filter == selected).unwrap_or_default();
        let filters = self.stop_of("agents-filter", Form::Control.corner(), move |view, event, _, cx| {
            let Some(to) = keys::choice_key(event.keystroke.key.as_str(), current, Filter::ALL.len(), event.is_held) else { return false };
            choose(view, Filter::ALL[to], cx);
            true
        }, track, cx);
        let under_way = self.catalogue.shell_busy || !matches!(self.catalogue.status_read, crate::agents::recovery::login::StatusRead::Idle) || self.catalogue.runs_busy || !self.catalogue.checking.is_empty();
        let began_ago = self.catalogue.looked_at.map(|at| std::time::Instant::now().saturating_duration_since(at).as_secs());
        let look = agent_card::look_of(under_way, began_ago);
        let (said, ink) = match look {
            Look::Under => (tr!("Checking…").to_string(), theme.text_dim),
            Look::Fresh(secs) => (tr_f!("Checked {when}", when = crate::elapsed::ago(secs)), theme.text_dim),
            Look::Stale(secs) => (tr_f!("Last checked {when} · Refresh needed", when = crate::elapsed::ago(secs)), theme.warn),
            Look::Never => (tr!("Not checked yet").to_string(), theme.text_dim),
        };
        let again = (look != Look::Under).then(|| {
            let press = widgets::button("agents-look-again", tr!("Check again"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.catalogue_look_again(cx)));
            named(press, || "agents-look-again".to_string()).into_any_element()
        });
        let words = named(div().flex_none().text_size(px(calm::HINT_SIZE)).line_height(px(calm::HINT_LINE)).text_color(ink).child(SharedString::from(said)), || "agents-look-says".to_string());
        let body = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .flex_none()
            .px(px(controls::MD))
            .pb(px(controls::SM))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(controls::MD))
            .gap_y(px(controls::XS))
            .child(filters)
            .child(div().flex().items_center().gap(px(controls::SM)).child(words).children(again));
        Item::Block { label: "", #[cfg(test)] words: "", body: named(body, || "agents-summary".to_string()).into_any_element() }
    }

    // ---- Agent settings -----------------------------------------------------------------------------

    /// The line under the row of tabs on the tab of an agent: who the rows are for.
    pub(super) fn agent_tab_scope(&self, agent: welcome::Agent) -> Item {
        self.tab_scope_line("agents-scope-agent", tr_f!("Only {agent}", agent = agent.title()))
    }

    /// The door of the card of an agent to Customize, narrowed to it: a line in a card of its own, which opens the sheet on the first kind that the agent may have (the others are pills beside it). None for an
    /// agent that has no kind at all. The destination is the one that the list's own door and the rows of what the agent has open.
    pub(super) fn agent_customize_door(&self, row: &Listed<'_>, cx: &mut Context<Self>) -> Option<Item> {
        let vendor = row.agent.id();
        let kind = crate::vendors::customize::kinds_here(&[vendor.spec()]).first().copied()?;
        let open: Flip = Rc::new(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomizeFor(kind, vendor))));
        let control = glyph(assets::CHEVRON_RIGHT, controls::ICON, self.theme.text_dim);
        let Item::Row(made) = self.calm_told(CUSTOMIZE_AGENT, Some((tr!(CUSTOMIZE_AGENT_ABOUT).to_string(), self.theme.text_dim)), CUSTOMIZE_AGENT_WORDS, control) else { return None };
        let door = calm::ListLine::new(Item::Row(Row { flip: Some(open), ..made })).probe("agent-page-customize");
        Some(self.calm_list(tr!(CUSTOMIZE_AGENT), CUSTOMIZE_AGENT_WORDS, vec![door]))
    }

    // ---- Thread -------------------------------------------------------------------------------------

    /// The tab Thread: what holds for the Threads of every agent, in the order a person meets it: the field (which key sends, what it does while the agent works, what goes along when a Thread goes on with
    /// another agent), how a Thread reads, and how a session lives.
    pub(super) fn thread_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![self.tab_scope_line("agents-scope-thread", tr!(SCOPE_THREAD).to_string())];
        items.extend(self.calm_group(calm::Group { title: COMPOSER }, self.thread_composer_rows(cx)));
        items.extend(self.calm_group(calm::Group { title: READING }, self.thread_reading_rows(cx)));
        items.extend(self.calm_group(calm::Group { title: SESSIONS }, self.thread_session_rows(cx)));
        items
    }

    // ---- Workers & access -----------------------------------------------------------------------------

    /// The tab Workers & access: what agents may do in Cursio and the workers they may start (for all of them), what they are told, how a change is taken back, and last what each agent does of its own, as
    /// one card of lines that each open the card of that agent. Nothing here changes what an agent may do without a press: a row that hangs on a switch is drawn only while the switch is on.
    pub(super) fn workers_items(&self, lines: &[Listed<'_>], window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![self.tab_scope_line("agents-scope-workers", tr!(SCOPE_WORKERS).to_string())];
        let mut access = self.teach_access_rows(cx);
        access.push(self.workers_fence_row(cx));
        items.extend(self.calm_group(calm::Group { title: ACCESS }, access));
        items.extend(self.calm_group(calm::Group { title: WORKERS }, self.teach_worker_rows(cx)));
        let mut told = self.teach_told_rows(cx);
        told.push(self.custom_instructions_row(window, cx));
        told.extend(self.ask_words_items(window, cx));
        items.extend(self.calm_group(calm::Group { title: INSTRUCTIONS }, told));
        items.extend(self.calm_group(calm::Group { title: HISTORY }, self.checkpoint_items(cx)));
        if let Some(card) = self.workers_per_agent(lines, cx) {
            items.extend(self.calm_group(calm::Group { title: PER_AGENT }, vec![card]));
        }
        items
    }

    /// Whether the card of what each agent does of its own is drawn: some agent of the list is here.
    fn workers_per_agent_shown(&self, lines: &[Listed<'_>]) -> bool {
        lines.iter().any(|row| self.row_stand(row.entry, &row.state, &row.line) != Stand::NotInstalled)
    }

    /// The card `Per agent`: a line for each agent that is here, with what a new Thread of it is given of Cursio's tools (after the rule of the project and the master switch, so it is what really holds, not
    /// only what the agent was set to), what else it does of its own (how it comes back after a restart, where it opens, its model, effort and mode), and at the right whether it has settings of its own. A
    /// press opens the card of that agent, where each is changed: this card edits nothing and grants nothing.
    fn workers_per_agent(&self, lines: &[Listed<'_>], cx: &mut Context<Self>) -> Option<Item> {
        if !self.workers_per_agent_shown(lines) {
            return None;
        }
        let theme = self.theme;
        let view = self.shown();
        let mut made: Vec<calm::ListLine> = Vec::new();
        for row in lines.iter().filter(|row| self.row_stand(row.entry, &row.state, &row.line) != Stand::NotInstalled) {
            let (vendor, key) = (row.agent.id(), row.agent.spec().key);
            let tools = crate::agent_page::cursio::tools(vendor, &self.config, &view);
            let own = self.config.agent_start_of(vendor);
            let own_tools = own.is_some_and(|start| start.tools.is_some());
            // What else it does of its own: each is one setting, said as a count so that the line stays one line; the card of the agent has each of them by name.
            let others = [
                own.is_some_and(|start| start.resume.is_some()),
                own.is_some_and(|start| start.open_in.is_some()),
                own.is_some_and(|start| start.model.is_some() || start.effort.is_some() || start.mode.is_some()),
            ]
            .into_iter()
            .filter(|set| *set)
            .count();
            let mut says: Vec<String> = Vec::new();
            if own_tools {
                says.push(format!("{} \u{b7} {}", crate::agent_page::cursio::level_words(tools.given), tools.says.first().cloned().unwrap_or_default()));
                says.extend(tools.says.iter().skip(1).cloned());
            } else {
                says.extend(tools.says.iter().cloned());
            }
            if others > 0 {
                says.push(tr_n!(others, "{n} other setting of its own", "{n} other settings of its own", n = others));
            }
            let hint = says.join(" \u{b7} ");
            let differs = own_tools || others > 0;
            let value = self.more_value(format!("agents-per-{key}-value"), if differs { tr!("Own settings") } else { tr!("As all agents") });
            let control = div().flex().items_center().gap(px(controls::SM)).child(value).child(glyph(assets::CHEVRON_RIGHT, controls::ICON, theme.text_dim));
            let open: Flip = Rc::new(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.agent_page_show(Tab::Agent, Some(vendor), window, cx);
                this.expanded_advanced.insert(ADVANCED_AGENT);
            }));
            let Item::Row(line) = self.calm_told(row.agent.title(), Some((hint, theme.text_dim)), "", control) else { continue };
            made.push(calm::ListLine::new(Item::Row(Row { flip: Some(open), ..line })).probe(format!("agents-per-{key}")));
        }
        Some(self.calm_list(tr!(PER_AGENT), PER_AGENT_WORDS, made))
    }

    // ---- the table of the search ----------------------------------------------------------------------

    /// What a search looks through on the page of the agents, tab by tab, in the order each tab draws it. The frames of the card of an agent are listed with no group (a hit on one takes the page to the card
    /// of an agent, which opens its own fold where the frame stands behind it); a row that hangs on a switch is listed only while the switch is on, as the tab draws it (`calm::dependents`). A hit goes to
    /// the tab that holds it (`agent_tab_of`), and what is behind a fold opens the fold.
    pub(in crate::settings_ui) fn agents_entries(&self) -> Vec<(Tab, Hit)> {
        let more = Some(ADVANCED_AGENTS);
        let orchestration = &self.config.orchestration;
        let remote = self.config.remote_control;
        let on_cards = self.plan_settings_on_cards();
        let mut foot = self.plan_foot_searchable();
        let used = foot.pop();
        let hit = |title: &'static str, about: &'static str, words: &'static str| -> Hit { (tr!(title), tr!(about).to_string(), words, None) };

        // Connections: the list and the head over it, the agent a new Thread starts with, what an agent's `Update` does, then what is behind the fold.
        let mut connections: Vec<Hit> = vec![
            (tr!(AGENT_LIST), String::new(), AGENT_LIST_WORDS, None),
            hit(everyone::DEFAULT_AGENT, everyone::DEFAULT_AGENT_ABOUT, everyone::DEFAULT_AGENT_WORDS),
            hit(page_more::AGENT_RETURN_TITLE, page_more::AGENT_RETURN_DETAIL, page_more::AGENT_RETURN_WORDS),
        ];
        if !on_cards {
            connections.extend(foot.iter().cloned().map(|(title, about, words, _)| (title, about, words, more)));
        }
        connections.extend(used.map(|(title, about, words, _)| (title, about, words, more)));
        connections.extend([
            (tr!(page_more::ADD_AGENT), tr!("Start command runs without a shell.").to_string(), page_more::ADD_AGENT_WORDS, more),
            (tr!(page_more::PROGRAMS), tr!("Cursio watches these like the agents it knows").to_string(), page_more::PROGRAMS_WORDS, more),
            (tr!(page_more::PALETTE_AGENTS), String::new(), page_more::PALETTE_AGENTS_WORDS, more),
            (tr!(super::super::profiles_card::PROFILES), String::new(), super::super::profiles_card::PROFILES_WORDS, more),
            (tr!(super::super::find::FIND_AGENT), String::new(), super::super::find::FIND_AGENT_WORDS, more),
            (tr!(crate::settings_ui::leave::AGENTS_TITLE), tr!(crate::settings_ui::leave::AGENTS_ABOUT).to_string(), crate::settings_ui::leave::AGENTS_WORDS, more),
        ]);

        // Agent settings: the frames of the card, the three settings of the plans where a card holds them, the door to Customize, and what is behind the fold of the card.
        let frame = |(label, words): (&'static str, &'static str)| -> Hit { (tr!(label), String::new(), words, None) };
        let mut agent: Vec<Hit> = vec![frame(everyone::AGENT_FRAMES[0]), frame(everyone::AGENT_FRAMES[1])];
        if on_cards {
            agent.extend(foot.into_iter());
        }
        agent.extend(everyone::AGENT_FRAMES[2..4].iter().copied().map(frame));
        agent.push((tr!(CUSTOMIZE_AGENT), String::new(), CUSTOMIZE_AGENT_WORDS, None));
        agent.extend(everyone::AGENT_FRAMES_IN_MORE.iter().copied().map(frame));

        // Thread: the composer, the reading and the sessions, in the order they are drawn.
        let thread: Vec<Hit> = vec![
            (tr!(page_more::SEND_WITH), page_more::send_with_about().to_string(), page_more::SEND_WITH_WORDS, None),
            hit(page_more::SEND_WHILE_WORKING, page_more::SEND_WHILE_WORKING_ABOUT, page_more::SEND_WHILE_WORKING_WORDS),
            hit(page_more::QUEUE_SEND_NOW, page_more::QUEUE_SEND_NOW_ABOUT, page_more::QUEUE_SEND_NOW_WORDS),
            hit(page_more::SWITCH_CARRIES, page_more::SWITCH_CARRIES_ABOUT, page_more::SWITCH_CARRIES_WORDS),
            hit(page_more::OFFER_COMPACT, page_more::OFFER_COMPACT_ABOUT, page_more::OFFER_COMPACT_WORDS),
            hit(page_more::SUGGEST_NEXT, page_more::SUGGEST_NEXT_ABOUT, page_more::SUGGEST_NEXT_WORDS),
            hit(page_more::SPELL_CHECK, page_more::SPELL_CHECK_ABOUT, page_more::SPELL_CHECK_WORDS),
            (tr!(page_more::THREAD_SHOWS), page_more::thread_shows_says(self.config.thread_shows()).to_string(), page_more::THREAD_SHOWS_WORDS, None),
            hit(page_more::THREAD_WIDTH, page_more::THREAD_WIDTH_ABOUT, page_more::THREAD_WIDTH_WORDS),
            hit(page_more::WRAP_CODE, page_more::WRAP_CODE_ABOUT, page_more::WRAP_CODE_WORDS),
            hit(page_more::THREAD_TEXT, page_more::THREAD_TEXT_ABOUT, page_more::THREAD_TEXT_WORDS),
            hit(page_more::DIFF_VIEW, page_more::DIFF_VIEW_ABOUT, page_more::DIFF_VIEW_WORDS),
            hit(page_more::STICKY_PROMPT, page_more::STICKY_PROMPT_ABOUT, page_more::STICKY_PROMPT_WORDS),
            hit(page_more::STICKY_TODOS, page_more::STICKY_TODOS_ABOUT, page_more::STICKY_TODOS_WORDS),
            hit(page_more::DRAW_VISUALS, page_more::DRAW_VISUALS_ABOUT, page_more::DRAW_VISUALS_WORDS),
            hit(page_more::COMPUTER_CARD, page_more::COMPUTER_CARD_ABOUT, page_more::COMPUTER_CARD_WORDS),
            hit(page_more::SHOW_STATUS_BAR, page_more::SHOW_STATUS_BAR_ABOUT, page_more::SHOW_STATUS_BAR_WORDS),
            hit(page_more::SHOW_TIPS, page_more::SHOW_TIPS_ABOUT, page_more::SHOW_TIPS_WORDS),
            hit(page_more::LET_SLEEP, page_more::LET_SLEEP_ABOUT, page_more::LET_SLEEP_WORDS),
            hit(page_more::RESUME_AGENTS, page_more::RESUME_AGENTS_ABOUT, page_more::RESUME_AGENTS_WORDS),
            hit(page_more::SCRATCH_THREADS, page_more::SCRATCH_THREADS_ABOUT, page_more::SCRATCH_THREADS_WORDS),
            (tr!(page_more::SEARCH_THREADS), page_more::search_threads_about().to_string(), page_more::SEARCH_THREADS_WORDS, None),
        ];

        // Workers & access: access, workers, instructions, history, and the card of what each agent does of its own.
        let mut workers: Vec<Hit> = vec![(tr!(teach_page::REMOTE_CONTROL), teach_page::remote_control_words(remote).to_string(), teach_page::REMOTE_CONTROL_WORDS, None)];
        if remote {
            workers.push((tr!(teach_page::BRING_FRONT), teach_page::focus_words(self.config.agents_may_focus).to_string(), teach_page::BRING_FRONT_WORDS, None));
        }
        workers.push(hit(page_more::FENCE_AGENTS, page_more::FENCE_AGENTS_ABOUT, page_more::FENCE_AGENTS_WORDS));
        if remote {
            workers.push((
                tr!(teach_page::START_AGENTS),
                teach_page::caps_words(orchestration.enabled, orchestration.max_depth, orchestration.max_children),
                teach_page::START_AGENTS_WORDS,
                None,
            ));
        }
        if remote && orchestration.enabled {
            workers.extend([
                (tr!(teach_page::HELPERS_OPEN), teach_page::helpers_open_words(orchestration.helpers_open).to_string(), teach_page::HELPERS_OPEN_WORDS, None),
                (tr!(teach_page::HELPERS_CLOSE), teach_page::helpers_close_words(orchestration.helpers_close).to_string(), teach_page::HELPERS_CLOSE_WORDS, None),
                hit(teach_page::LEVELS_DOWN, teach_page::LEVELS_DOWN_ABOUT, teach_page::LEVELS_DOWN_WORDS),
                hit(teach_page::AGENTS_EACH, teach_page::AGENTS_EACH_ABOUT, teach_page::AGENTS_EACH_WORDS),
            ]);
        }
        workers.extend([
            (teach_page::work_limit_title(), teach_page::work_limit_about().to_string(), teach_page::WORK_LIMIT_WORDS, None),
            (tr!(teach_page::TELL_AGENTS), teach_page::tell_agents_words(), "tell agents hint session start cursio", None),
            (tr!(teach_page::NAME_TABS), teach_page::name_tabs_words(self.config.agents_name_tabs).to_string(), teach_page::NAME_TABS_WORDS, None),
            (
                tr!(instructions_row::CUSTOM_INSTRUCTIONS),
                instructions_row::count_words_of(&self.config.custom_instructions),
                instructions_row::CUSTOM_INSTRUCTIONS_WORDS,
                None,
            ),
            (tr!(ask_words::ASK_WORDS), String::new(), ask_words::ASK_WORDS_WORDS, None),
            hit(checkpoints_page::CHECKPOINTS, checkpoints_page::CHECKPOINTS_ABOUT, checkpoints_page::CHECKPOINTS_WORDS),
        ]);
        if self.workers_per_agent_shown(&self.agent_page_lines()) {
            workers.push((tr!(PER_AGENT), String::new(), PER_AGENT_WORDS, None));
        }

        [(Tab::Connections, connections), (Tab::Agent, agent), (Tab::Thread, thread), (Tab::Workers, workers)]
            .into_iter()
            .flat_map(|(tab, hits)| hits.into_iter().map(move |hit| (tab, hit)))
            .collect()
    }

    /// The whole table of the page of the agents, for the search: every tab's, in the order of the tabs.
    pub(in crate::settings_ui) fn agents_searchable(&self) -> Vec<Hit> {
        self.agents_entries().into_iter().map(|(_, hit)| hit).collect()
    }

    /// The tab that holds the row called `title`, none for a title that no tab of the page has.
    pub(in crate::settings_ui) fn agent_tab_of(&self, title: &str) -> Option<Tab> {
        self.agents_entries().into_iter().find(|(_, hit)| hit.0 == title).map(|(tab, _)| tab)
    }
}
