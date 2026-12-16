//! The first tab of the Tools page: one agent named at the top, and under its name what it may do with Cursio, each line saying where it comes from; what holds for every agent is
//! under that, apart, and says so.
//!
//! Nothing here decides anything. The level of Cursio's tools for the agent is what the agent's own page shows (`agent_page::cursio::tools`, which asks `View::tools_for`: the agent's
//! own word, else the general level, lowered by the rule of the project and shut by the master switch), written the way that page writes it (`Pick::AgentStart`); what its own list of tools
//! says is `Stands`, as it always was; and its own permission rules are what the Agents page reads out of its settings file (`allowed::own_of`), read here off the window thread and kept
//! under the agent they are about. A rule that was not read is `Not read yet` and never `None set`, and nothing is written for the agent that is not on show.

use super::tabs::Rules;
use super::*;
use crate::agent_page::cursio as model;
use crate::config::{ChatTools, StartWord};
use crate::config_edit::Pick;
use catalogue_page::agent_page::allowed::{Own, own_of};

/// The name of the chooser of the agent to the scripts: the chip is `select-tools-chooser`.
pub(super) const CHOOSER: &str = "tools-chooser";

/// The title of the group of rows of the chosen agent: the chip over it names the agent, and the line under it says whose it is and what is in it.
const ACCESS_TITLE: &str = tr_const!("Access");
/// The group of what holds for every agent, and what it says of itself.
pub(super) const SHARED_TITLE: &str = tr_const!("All agents");
const SHARED_ABOUT: &str = tr_const!("These hold for all agents. What is chosen for one agent above comes first");
/// What the page says while the agents have not been looked for yet.
const NOT_LOOKED_FOR: &str = tr_const!("Looking for the agents on this computer\u{2026}");

/// The three rows of the chosen agent: what its Threads are given (its own level, or the general one), what is on its own list of tools, and its own permission rules.
const LEVEL_TITLE: &str = tr_const!("Its tools from Cursio");
const LEVEL_WORDS: &str = "agent level tools threads same as all agents own set project rule lowers remote control source";
const LIST_TITLE: &str = tr_const!("Tools on its own list");
const LIST_WORDS: &str = "agent own list mcp server give update take away has tools no tools source";
const RULES_TITLE: &str = tr_const!("Its own rules");
const RULES_WORDS: &str = "agent own permission permissions rules allow deny ask settings file source";
const OPEN_ITS_PAGE: &str = tr_const!("Open its page");
/// What the line of the own rules says where the card of the agent holds no place for them and no screen lists them.
const RULES_UNKNOWN: &str = tr_const!("Cursio does not read this agent's rules yet. Its own settings hold them");
/// What the line of the agent's own list says under its name, by where the words come from.
const LIST_SOURCE: &str = tr_const!("From its own list of tools");
const LIST_NOT_CHANGED: &str = tr_const!("Cursio does not change its list");
const LIST_WAITS: &str = tr_const!("Another change is going on");

/// The words that find the card of the threads' switch: its name, and what it is.
pub(super) const THREADS_WORDS: &str = "threads in cursio thread chat chats acp cockpit master switch tools on off project";

/// The line under `Access` that names the agent, kept once for each name: a line of a group is a text that lives as long as the program, and there are as many of these as there are agents.
fn access_about(name: &str) -> &'static str {
    static TITLES: std::sync::Mutex<Vec<(String, &'static str)>> = std::sync::Mutex::new(Vec::new());
    let said = tr_f!("For {agent} only. Each line says where it comes from", agent = name);
    let mut kept = TITLES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, text)) = kept.iter().find(|(held, _)| *held == said) {
        return text;
    }
    let text: &'static str = Box::leak(said.clone().into_boxed_str());
    kept.push((said, text));
    text
}

/// How an agent is told in the chooser: its name, and that it is not installed where it is not.
pub(super) fn chooser_label(entry: &ToolEntry) -> String {
    if entry.here { entry.agent.title().to_string() } else { format!("{} \u{b7} {}", entry.agent.title(), tr!("Not installed")) }
}

/// What an agent's own permission rules came to, read from its settings file the way the Agents page reads it: where the project is the front tab's folder, else the home. Done off the
/// window's thread by the page; a test calls it with the home that it made (`agent_sheet::test_home`).
pub(super) fn read_rules(vendor: VendorId, project: &std::path::Path) -> Option<Own> {
    let places = crate::agent_sheet::Places::here(vendor);
    let facts = crate::agent_sheet::Facts::read_in(vendor, &places, project);
    own_of(vendor, facts.as_ref().and_then(|facts| facts.file.as_ref()), facts.as_ref())
}

/// The mark of an agent in the chooser: its logo on its own tile, and a quiet tile with a grey dot for one that is not on this computer.
fn chooser_mark(name: &str, here: bool, theme: Theme) -> Div {
    const SIZE: f32 = 20.0;
    let logo = crate::mark::auto_logo(name);
    if !here {
        let face = match logo {
            Some(path) => glyph(path, controls::in_tile(SIZE), theme.text_faint).into_any_element(),
            None => div().text_size(px(widgets::initials_size(SIZE, 2))).text_color(theme.text_faint).child(SharedString::from(crate::rail::monogram(name))).into_any_element(),
        };
        return div().relative().size(px(SIZE)).flex_none().flex().items_center().justify_center().shaped(Form::of_side(SIZE)).tone(&theme, Tone::Sunken).child(face);
    }
    let face = match logo {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(crate::rail::monogram(name)),
    };
    widgets::brand_tile(SIZE, crate::mark::auto_rgb(name), face, None, theme)
}

impl SettingsView {
    /// Asks for what the chosen agent's own rules come to, off the window's thread, unless that is known or being read. A late answer is kept under its agent (`tools_rules_got`).
    pub(in crate::settings_ui) fn tools_rules_ask(&mut self, cx: &mut Context<Self>) {
        let Some(vendor) = self.tools_chosen().map(|entry| entry.agent.id()) else { return };
        if self.tools_memory.rules.contains_key(&vendor) {
            return;
        }
        self.tools_memory.rules.insert(vendor, Rules::Reading);
        // The folder of the front tab, where there is one: what an agent keeps in a project is read from there.
        let project = self.front.as_ref().map(|front| front.root.clone()).unwrap_or_else(crate::os_paths::home_dir);
        // A test reads nothing out of the way: it says what was read (`tools_rules_got`).
        if cfg!(test) {
            return;
        }
        let read = cx.spawn(async move |this, cx| {
            let own = cx.background_executor().spawn(async move { read_rules(vendor, &project) }).await;
            let _ = this.update(cx, |this, cx| this.tools_rules_got(vendor, own, cx));
        });
        self.tools_memory.reads.push(read);
    }

    /// What the read of an agent's own rules brought. It is kept for that agent, whichever agent is on show now.
    pub(in crate::settings_ui) fn tools_rules_got(&mut self, vendor: VendorId, own: Option<Own>, cx: &mut Context<Self>) {
        self.tools_memory.rules.insert(vendor, Rules::Read(own));
        cx.notify();
    }

    /// The items of the first tab, under the strip of tabs: the chooser of the agent, the agent's access, and what holds for every agent.
    pub(super) fn tools_permission_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![self.tools_chooser(cx)];
        match self.tools_chosen() {
            Some(entry) => {
                items.push(Item::Heading(tr!(ACCESS_TITLE)));
                items.push(Item::About(access_about(entry.agent.title())));
                items.push(self.tools_access_card(entry, cx));
            }
            None => items.push(self.tools_unread_card()),
        }
        items.push(Item::Heading(tr!(SHARED_TITLE)));
        items.push(Item::About(tr!(SHARED_ABOUT)));
        items.push(Item::Card { label: tr!(LEVELS_LABEL), #[cfg(test)] words: LEVELS_WORDS, body: self.tools_levels(cx).into_any_element() });
        items.push(Item::Card {
            label: tr!(mcp_setup::TOOLS_FOR_THREADS),
            #[cfg(test)]
            words: THREADS_WORDS,
            body: self.list_card(vec![self.tools_threads_row(cx)]).into_any_element(),
        });
        items
    }

    /// The card of the access while no agent is named, which is until the agents have been read: one quiet line in the place of the lines, so that the page holds the card that the search finds.
    fn tools_unread_card(&self) -> Item {
        let theme = self.theme;
        let card = controls::settings_card(&theme)
            .child(div().w_full().px(px(controls::MD)).py(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!(NOT_LOOKED_FOR)));
        Item::Card { label: tr!(page_words::AGENTS_WITH_THE_TOOLS), #[cfg(test)] words: agents_words(), body: card.into_any_element() }
    }

    /// The chooser: the agent named at the top, as a chip with its mark that opens the list of the agents. The agents that are not installed stand behind their one line, as the Agents list has
    /// them. Nothing is written by a choice: it is what the rows below are about.
    fn tools_chooser(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let listed = self.tools_listed();
        let chosen = self.tools_chosen().map(|entry| entry.agent);
        let at = chosen.and_then(|agent| listed.iter().position(|entry| entry.agent == agent));
        let labels: Vec<SharedString> = listed.iter().map(|entry| SharedString::from(chooser_label(entry))).collect();
        let marks: Vec<(&'static str, bool)> = listed.iter().map(|entry| (entry.agent.title(), entry.here)).collect();
        let agents: Vec<welcome::Agent> = listed.iter().map(|entry| entry.agent).collect();
        let this = cx.entity();
        let on_pick = move |ix: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(agent) = agents.get(ix).copied() {
                this.update(cx, |this, cx| this.tools_choose(agent, cx));
            }
        };
        let select = controls::select(CHOOSER, labels, at, theme, on_pick)
            .empty(tr!(NOT_LOOKED_FOR))
            .leading(move |ix| marks.get(ix).map_or_else(|| div().into_any_element(), |(name, here)| chooser_mark(name, *here, theme).into_any_element()))
            .within(self.scroll.bounds())
            .stop(self.stop(CHOOSER, cx));
        let (here, missing) = (self.tools.iter().filter(|entry| entry.here).count(), self.tools.iter().filter(|entry| !entry.here).count());
        let line = (here > 0 && missing > 0).then(|| self.tools_missing_line(missing, cx));
        // The words about the agents that are not installed stand beside the chip, and under it where the page is too narrow for both.
        let body = div().w_full().flex_none().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::XS)).child(div().flex_none().flex().child(select)).children(line);
        Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }

    /// The card of what the chosen agent may do: what its Threads are given, what is on its own list of tools, and its own permission rules, each with where it comes from.
    fn tools_access_card(&self, entry: &ToolEntry, cx: &mut Context<Self>) -> Item {
        let vendor = entry.agent.id();
        let lines = vec![self.tools_level_line(vendor, cx), self.tools_list_line(entry, cx), self.tools_rules_line(vendor, cx)];
        self.calm_list(tr!(page_words::AGENTS_WITH_THE_TOOLS), agents_words(), lines)
    }

    /// What Threads of this agent are given: a menu of the general level and the levels of its own, written for this agent alone (`[agent_start.NAME] tools`). The line under it says where the
    /// level that stands comes from, as the agent's own page does, and what lowers it. The menu writes for the agent that it was drawn for, whichever agent is on show when it is used.
    fn tools_level_line(&self, vendor: VendorId, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let tools = model::tools(vendor, &self.config, &self.shown());
        let labels: Vec<SharedString> = tools.entries.iter().map(|entry| SharedString::from(entry.shown.clone())).collect();
        let levels: Vec<Option<ChatTools>> = tools.entries.iter().map(|entry| entry.level).collect();
        let (lit, this) = (tools.lit, cx.entity());
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if at == lit {
                return;
            }
            if let Some(level) = levels.get(at).copied() {
                this.update(cx, |this, cx| this.pick(Pick::AgentStart(vendor.spec().key, StartWord::Tools, level.map(|level| level.word().to_string())), cx));
            }
        };
        let select = controls::select("tools-agent-level", labels, Some(lit), theme, on_pick).within(self.scroll.bounds()).stop(self.stop("tools-agent-level", cx));
        let ink = if self.config.remote_control { theme.text_dim } else { theme.warn };
        let says = SharedString::from(tools.says.join(" \u{b7} "));
        let row = self.row_told(tr!(LEVEL_TITLE), (!says.is_empty()).then_some((says, ink)), LEVEL_WORDS, select);
        calm::ListLine::new(calm::calmed(row)).probe("tools-line-level")
    }

    /// What is on the agent's own list of tools: where it stands in a word, and the step that is left (`Give`, `Update`, `Take away`). The sentences of what that means, what the agent can do
    /// with it and what the last change said stand under the line. A change that is going on for ANY agent holds the steps of every other, which say so.
    fn tools_list_line(&self, entry: &ToolEntry, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let agent = entry.agent;
        let slug = probe::slug(agent.title(), String::new);
        let wanted = self.config.tools.set;
        let stands = self.tool_stands(entry);
        let tone = self.tool_tone(&stands);
        let give = entry.give();
        let waits = self.tools_busy.is_some() && !matches!(stands, Stands::Working);
        let word = named(div().flex_none().whitespace_nowrap().text_size(px(12.0)).text_color(tone).child(stands.word()), {
            let slug = slug.clone();
            move || format!("tools-state-{slug}")
        });
        let step = stands.step().map(|label| {
            let slug = slug.clone();
            named(
                widgets::button(SharedString::from(format!("tools-give-btn-{slug}")), label, Kind::Secondary, theme).disabled(waits).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(give) = give {
                        this.change_tools(give, false, cx);
                    }
                })),
                move || format!("tools-give-{slug}"),
            )
        });
        let take = stands.can_take().then(|| {
            let slug = slug.clone();
            named(
                widgets::button(SharedString::from(format!("tools-take-btn-{slug}")), tr!("Take away"), Kind::Quiet, theme).disabled(waits).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(give) = give {
                        this.change_tools(give, true, cx);
                    }
                })),
                move || format!("tools-take-{slug}"),
            )
        });
        let control = div().flex_none().flex().items_center().gap(px(controls::SM)).child(word).children(step).children(take);
        // Under the title, what it says of where the line stands is the state's own word where there is no list to speak of, else where the line comes from.
        let source = match &stands {
            Stands::Working | Stands::NotHere | Stands::Cannot(_) => stands.word(),
            Stands::Apart(..) => tr!(LIST_NOT_CHANGED),
            _ if waits => tr!(LIST_WAITS),
            _ => tr!(LIST_SOURCE),
        };
        let row = self.row_told(tr!(LIST_TITLE), Some((SharedString::from(source), theme.text_dim)), LIST_WORDS, control);
        let said = self.tools_said.iter().find(|(said_of, ..)| Some(*said_of) == give);
        let note = tools_note(agent, entry.here).map(|text| {
            let slug = slug.clone();
            named(div().child(SharedString::from(text)).text_color(theme.text_dim), move || format!("tools-note-{slug}"))
        });
        let line = |text: String, colour: Hsla| div().text_color(colour).child(SharedString::from(text));
        let under = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .px(px(controls::MD))
            .pb(px(controls::MD))
            .text_size(px(12.0))
            .line_height(px(17.0))
            .child(named(line(stands.sentence(wanted), theme.text_dim), {
                let slug = slug.clone();
                move || format!("tools-why-{slug}")
            }))
            .children(stands.can_line(wanted).map(|text| line(text, theme.text_dim)))
            .children(stands.count_line(wanted, entry.finds_tools_when_needed()).map(|text| line(text, theme.text_dim)))
            .children(note)
            .when_some(said, |under, (_, text, bad)| under.child(line(text.clone(), if *bad { theme.danger } else { theme.text_dim })));
        calm::ListLine::new(calm::calmed(row)).probe(format!("tools-row-{slug}")).under(Some(under.into_any_element()))
    }

    /// What the line of an agent's own rules says: the value at its right, the sentence under its title, and whether it is a fault. What was read for THIS agent and nothing else is used: a late
    /// answer for another agent is kept under that one.
    pub(super) fn tools_rules_shown(&self, vendor: VendorId) -> (String, String, bool) {
        match self.tools_memory.rules.get(&vendor) {
            None => (tr!("Not read yet").to_string(), String::new(), false),
            Some(Rules::Reading) => (tr!("Reading\u{2026}").to_string(), String::new(), false),
            Some(Rules::Read(Some(own))) => (own.value.clone(), own.says.clone(), own.fault),
            Some(Rules::Read(None)) => (tr!("Not read yet").to_string(), tr!(RULES_UNKNOWN).to_string(), false),
        }
    }

    /// The agent's own permission rules, which only its own settings change: how many its file lists, or that none is set, or that they were not read; where they are; and the way to the page
    /// of the agent, which lists them one by one. Before the answer comes the line says it is being read, and where nothing was asked it says `Not read yet`: an unknown is never `None set`.
    fn tools_rules_line(&self, vendor: VendorId, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let (value, says, fault) = self.tools_rules_shown(vendor);
        let value = named(div().flex_none().whitespace_nowrap().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(value)), || "tools-rules-value".to_string());
        let open = named(
            widgets::button("tools-rules-open-btn", tr!(OPEN_ITS_PAGE), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.show_agent(vendor, window, cx))),
            || "tools-rules-open".to_string(),
        );
        let control = div().flex_none().flex().items_center().gap(px(controls::SM)).child(value).child(open);
        let ink = if fault { theme.warn } else { theme.text_dim };
        let row = self.row_told(tr!(RULES_TITLE), (!says.is_empty()).then(|| (SharedString::from(says), ink)), RULES_WORDS, control);
        // The foot of the card says when what is given or chosen applies. A rule over it parts it from the line of the rules, which it is not about.
        let foot = div().w_full().flex_none().relative().child(calm::rule(&theme)).child(self.tools_restart_note().pt(px(controls::SM)).pb(px(controls::MD)));
        calm::ListLine::new(calm::calmed(row)).probe("tools-line-rules").under(Some(foot.into_any_element()))
    }

    /// The note at the foot of the card of an agent: when the tools and the MCP servers apply, which is what a person who gave them and sees nothing is looking for.
    fn tools_restart_note(&self) -> Div {
        named(
            div().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(tr!(page_words::TOOLS_FOUND_AT_START)),
            || "tools-restart-note".to_string(),
        )
    }
}
