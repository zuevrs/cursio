//! The two tabs of the Tools page: what an agent may do (the first) and the browser (the second), and what the page remembers between frames: which tab is on show, which agent is chosen
//! on the first, and what that agent's own rules came to when they were read.
//!
//! The tab and the agent are what the person chose; they are never made from what is read. A search that lands on a row of the other tab, a link to one and a door of the palette take the
//! page to that tab (`tools_tab_for_row`, the way the Agents page takes the page of the agent that has a row), so that a row that is found is on the page that is on show.

use super::*;
use catalogue_page::agent_page::allowed::Own;
use std::collections::BTreeMap;

/// The names of the tabs, as the page says them.
pub(super) const PERMISSIONS_TAB: &str = tr_const!("Agent permissions");
pub(super) const BROWSER_TAB: &str = tr_const!("Browser");

/// Which of the two tabs is on show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::settings_ui) enum Tab {
    /// What each agent may do, with the agent named at the top.
    #[default]
    Permissions,
    /// The browser that agents use: how it stands, the panel, the address field's search, the zoom and the reset.
    Browser,
}

impl Tab {
    pub(super) const ALL: [Tab; 2] = [Tab::Permissions, Tab::Browser];

    /// What the tab is called.
    pub(super) fn title(self) -> &'static str {
        match self {
            Tab::Permissions => tr!(PERMISSIONS_TAB),
            Tab::Browser => tr!(BROWSER_TAB),
        }
    }

    /// What a script presses the tab by.
    pub(super) fn probe(self) -> &'static str {
        match self {
            Tab::Permissions => "tools-tab-permissions",
            Tab::Browser => "tools-tab-browser",
        }
    }

    /// The tab in one word that does not change with the language, for the dump of the page.
    pub(super) fn word(self) -> &'static str {
        match self {
            Tab::Permissions => "permissions",
            Tab::Browser => "browser",
        }
    }
}

/// What one agent's own permission rules came to when they were read, which is done out of the way of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Rules {
    /// The files are being read.
    Reading,
    /// What the card of the agent and its settings file say; none where the card holds no place for the rules and no screen lists them, so that nothing is known and nothing is said of them.
    Read(Option<Own>),
}

/// What the Tools page remembers: the tab, the agent that is chosen, and what each agent's own rules came to. A late answer is kept under the agent that it is about, so that it can never show
/// under another.
#[derive(Default)]
pub(in crate::settings_ui) struct Memory {
    pub(super) tab: Tab,
    /// The agent that the person chose at the top of the first tab. It may be gone from the list since (the agents that are not installed were put behind their line, or the list was read again):
    /// `chosen_of` says which agent stands for it then.
    pub(super) agent: Option<welcome::Agent>,
    pub(in crate::settings_ui) rules: BTreeMap<VendorId, Rules>,
    /// The reads that are going on. They are kept and not replaced, so that a read of one agent is not dropped when another is chosen while it is going.
    pub(in crate::settings_ui) reads: Vec<gpui_kit::Task<()>>,
}

/// The agent whose access the page shows: the one that was chosen where it is still in the list, else the first agent that is on this Mac, else the first in the list. `listed` is the list
/// as the page draws it, in order; none where nothing is listed (the agents are not read yet).
pub(super) fn chosen_of(listed: &[(welcome::Agent, bool)], pick: Option<welcome::Agent>) -> Option<welcome::Agent> {
    pick.filter(|pick| listed.iter().any(|(agent, _)| agent == pick))
        .or_else(|| listed.iter().find(|(_, here)| *here).map(|(agent, _)| *agent))
        .or_else(|| listed.first().map(|(agent, _)| *agent))
}

/// The tab that holds a row of the page, by the title it is searched by; none for a row that stands on both, which no row does.
pub(super) fn tab_of(title: &str, browser_titles: &[&str]) -> Tab {
    if browser_titles.contains(&title) { Tab::Browser } else { Tab::Permissions }
}

impl SettingsView {
    /// The strip of the two tabs, drawn as the Terminal page draws its own (`terminal_tabs`): the words in a line, the open one dark and underlined, and the line under them both. It is one stop of the
    /// Tab key whose arrows choose inside it, and a block that a search does not list (the tabs are not settings). Where the window is too narrow for the words they go on to a second line.
    pub(super) fn tools_tab_strip(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let current = self.tools_memory.tab;
        let at = Tab::ALL.iter().position(|tab| *tab == current).unwrap_or(0);
        let (height, side) = (terminal_tabs::TAB_HEIGHT, terminal_tabs::TAB_SIDE);
        let tabs = Tab::ALL.iter().enumerate().map(|(place, &tab)| {
            let chosen = tab == current;
            let title = SharedString::from(tab.title());
            let el = div()
                .id(SharedString::from(tab.probe()))
                .relative()
                .flex_none()
                .h(px(height))
                .px(px(side))
                .flex()
                .items_center()
                .cursor_pointer()
                .shaped(Form::Control)
                .when(!chosen, |el| el.lit_shaped(&theme, Lit::Tab))
                .text_size(px(13.0))
                .font_weight(if chosen { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL })
                .text_color(controls::ink(if chosen { controls::State::Active } else { controls::State::Rest }, &theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let stop = this.stop("tools-tabs", cx);
                    window.focus(&stop, cx);
                    this.tools_show_tab(tab, cx);
                }))
                .child(title.clone())
                .when(chosen, |el| el.child(div().absolute().left(px(side)).right(px(side)).bottom_0().h(px(2.0)).rounded_t(px(1.0)).bg(theme.text)));
            let el = el.role(gpui_kit::Role::Tab).aria_label(title).aria_selected(chosen).aria_position_in_set(place + 1).aria_size_of_set(Tab::ALL.len());
            probe::named(el, move || tab.probe().to_string())
        });
        let line = div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(design::line(&theme, Tone::Card));
        let strip = div().id("tools-tab-list").w_full().relative().flex().flex_wrap().items_center().gap_x(px(controls::XS)).pb(px(1.0)).children(tabs).child(line).role(gpui_kit::Role::TabList);
        let stop = self.stop_of(
            "tools-tabs",
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), at, Tab::ALL.len(), event.is_held) else { return false };
                if to != at {
                    this.tools_show_tab(Tab::ALL[to], cx);
                }
                true
            },
            strip,
            cx,
        );
        Item::Block { label: "", #[cfg(test)] words: "", body: div().w_full().child(stop.w_full()).into_any_element() }
    }

    /// Puts a tab on show. The agent that was chosen and what was read of it are kept: the tab is only which part of the page is drawn.
    pub(in crate::settings_ui) fn tools_show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tools_memory.tab != tab {
            self.tools_memory.tab = tab;
            cx.notify();
        }
    }

    /// The page that is on show is the tab that holds the row called `title` (a search that was gone to, a link, a door of the palette): what is found is never left on the tab that is not
    /// drawn. A title that no row of the browser has is the first tab's, and a page that is not the Tools page leaves the tab as it is.
    pub(in crate::settings_ui) fn tools_tab_for_row(&mut self, title: &'static str) {
        let browser = self.browser_titles();
        self.tools_memory.tab = tab_of(title, &browser);
    }

    /// The titles of the rows of the browser tab, as the table of the search lists them.
    pub(super) fn browser_titles(&self) -> Vec<&'static str> {
        self.browser_searchable().into_iter().map(|(title, ..)| title).collect()
    }

    /// The agent whose access is on show, or none while the list of the agents is empty.
    pub(in crate::settings_ui) fn tools_chosen(&self) -> Option<&ToolEntry> {
        let listed: Vec<(welcome::Agent, bool)> = self.tools_listed().iter().map(|entry| (entry.agent, entry.here)).collect();
        let agent = chosen_of(&listed, self.tools_memory.agent)?;
        self.tools.iter().find(|entry| entry.agent == agent)
    }

    /// The agents as the chooser lists them: those on this Mac, and the others only while their line is open (or where none is on this Mac, so that the list is not empty).
    pub(in crate::settings_ui) fn tools_listed(&self) -> Vec<&ToolEntry> {
        let here = self.tools.iter().filter(|entry| entry.here).count();
        let folded = here > 0 && !self.tools_missing_shown;
        self.tools.iter().filter(|entry| entry.here || !folded).collect()
    }

    /// Chooses the agent whose access is shown. What was read of the others stays; what the chosen one has is asked for if it was not.
    pub(in crate::settings_ui) fn tools_choose(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        if self.tools_memory.agent != Some(agent) {
            self.tools_memory.agent = Some(agent);
            self.tools_rules_ask(cx);
            cx.notify();
        }
    }
}
