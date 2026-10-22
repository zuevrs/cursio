//! The screens that plugins draw, as a window holds them: the tabs they add to the panel at the right of the panes, the document each
//! one shows, what the person does in it (it goes back to the plugin and to nothing else), and the blocks of the chat that a plugin
//! draws. What the server tells is `Reply::PluginSurface` and `Reply::PluginFence`; what the window says back is `Request::PluginInput`
//! and `Request::PluginFence`. What a document may hold is `tsp::panel`, and how it is drawn is `tsp_view`.
//!
//! The pure parts (which tabs there are, how many stand in the switch, whether a remembered tab is still there) are plain functions
//! with tests of their own; the rest is thin.

use super::*;
use crate::controls::{Phase, Room, StateBlock, Way, Why, state_block};
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::PluginDo;
use crate::tsp;
use crate::tsp_view::{PanelDoc, TspEvent, TspView};
use gpui_kit::AnyElement;
use plugins::{cut, shown_name};
use std::collections::BTreeMap;

// ---- tabs ----------------------------------------------------------------------------------------------------------------

/// How many tabs of plugins stand in the switch beside Files and Changes: the rest are behind an ellipsis.
pub(crate) const TABS_IN_SWITCH: usize = 2;
/// The most letters of a title that its tab shows.
const TITLE_SHOWN: usize = 14;
/// What a tab takes of the head: its margins, and about this much for each letter at 12 points.
const TAB_MARGINS: f32 = 20.0;
const TAB_LETTER: f32 = 6.6;
/// What the segment of the ellipsis takes.
const TAB_MORE: f32 = 30.0;

/// A tab at the right of the panes that a plugin's panel has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PluginTab {
    pub plugin: String,
    pub panel: String,
    pub title: String,
}

impl PluginTab {
    /// The words of its segment: the title, cut where it is long.
    pub fn shown(&self) -> String {
        cut(&self.title, TITLE_SHOWN)
    }

    /// What a script clicks (`ctl card-plugin-ID-PANEL`).
    pub fn probe(&self) -> String {
        format!("card-plugin-{}-{}", self.plugin, self.panel)
    }
}

/// How a plugin's tab is written in the layout that is kept: `plugin:ID:PANEL`.
pub(crate) fn saved_of_tab(plugin: &str, panel: &str) -> String {
    format!("plugin:{plugin}:{panel}")
}

/// The tab that a layout says the panel at the right showed, when it says a plugin's. The ids of plugins and panels have no colon.
pub(crate) fn tab_of_saved(saved: &str) -> Option<(String, String)> {
    let rest = saved.strip_prefix("plugin:")?;
    let (plugin, panel) = rest.split_once(':')?;
    (!plugin.is_empty() && !panel.is_empty() && !panel.contains(':')).then(|| (plugin.to_string(), panel.to_string()))
}

/// The tabs that plugins give the panel at the right: the panels of the plugins that are running, and of one that failed (its failure
/// is where its screen was, with a way to start it again), in the order of the list and of each manifest. A plugin with one panel
/// names its tab by the plugin.
pub(crate) fn tabs_of(plugins: &[PluginSummary]) -> Vec<PluginTab> {
    plugins
        .iter()
        .filter(|plugin| matches!(plugin.status, PluginStatus::Running | PluginStatus::Failed(_)))
        .flat_map(|plugin| {
            let single = plugin.panels.len() == 1;
            plugin.panels.iter().map(move |panel| PluginTab {
                plugin: plugin.id.clone(),
                panel: panel.id.clone(),
                title: if single || panel.title.trim().is_empty() { shown_name(plugin).to_string() } else { panel.title.clone() },
            })
        })
        .collect()
}

fn tab_room(tab: &PluginTab) -> f32 {
    TAB_MARGINS + TAB_LETTER * tab.shown().chars().count() as f32
}

/// How many of `tabs` stand in the switch of a panel `width` wide: two at most, fewer where the head has no room for them beside
/// Files, Changes and the way to put the panel away (and the ellipsis, when there are tabs behind it). The rest are behind the ellipsis.
pub(crate) fn tabs_in_switch(width: f32, tabs: &[PluginTab]) -> usize {
    (0..=tabs.len().min(TABS_IN_SWITCH)).rev().find(|&shown| card::HEAD_BARE + switch_extra(tabs, shown) <= width).unwrap_or(0)
}

/// How much wider than Files and Changes alone the switch is, with `shown` tabs of `tabs` in it and the ellipsis for the rest.
pub(crate) fn switch_extra(tabs: &[PluginTab], shown: usize) -> f32 {
    let inside: f32 = tabs.iter().take(shown).map(tab_room).sum();
    inside + if shown < tabs.len() { TAB_MORE } else { 0.0 }
}

/// Whether a tab that was remembered is still one: when the server has not said yet which plugins there are (`listed` is false), it
/// is, since there is nothing to judge it by; after, only when a plugin has it.
pub(crate) fn tab_stands(wanted: &(String, String), tabs: &[PluginTab], listed: bool) -> bool {
    !listed || tabs.iter().any(|tab| tab.plugin == wanted.0 && tab.panel == wanted.1)
}

// ---- what the window holds -----------------------------------------------------------------------------------------------

/// The panels of plugins that have a document in this window.
#[derive(Default)]
pub(crate) struct Panels {
    shown: BTreeMap<(String, String), Panel>,
    /// The server has said what the plugins are, once at least: a tab that was remembered is judged only after.
    pub listed: bool,
}

/// One panel: its document, and the view that draws it.
struct Panel {
    doc: Entity<PanelDoc>,
    view: Entity<TspView>,
    _hears: Subscription,
}

impl Workspace {
    /// The tabs that plugins give the panel at the right now.
    pub(super) fn plugin_tabs(&self) -> Vec<PluginTab> {
        tabs_of(&self.plugins)
    }

    /// The plugin's panel that the panel at the right shows, when it shows one.
    fn plugin_current(&self) -> Option<(&str, &str)> {
        let (plugin, panel) = self.files.card.plugin.as_ref().filter(|_| self.files.card.view == card::View::Plugin)?;
        Some((plugin.as_str(), panel.as_str()))
    }

    /// The list of plugins changed: a panel of a plugin that does not run (or no longer declares it) has nothing to show, and what the
    /// window held of it goes at once; the chat is told which blocks plugins draw.
    pub(super) fn plugin_panels_follow(&mut self, cx: &mut Context<Self>) {
        self.plugin_state.panels.listed = true;
        let alive: Vec<(String, String)> = self
            .plugins
            .iter()
            .filter(|plugin| plugin.status == PluginStatus::Running)
            .flat_map(|plugin| plugin.panels.iter().map(move |panel| (plugin.id.clone(), panel.id.clone())))
            .collect();
        let before = self.plugin_state.panels.shown.len();
        self.plugin_state.panels.shown.retain(|key, _| alive.contains(key));
        if self.plugin_state.panels.shown.len() != before {
            cx.notify();
        }
        let langs: Vec<(String, String)> = self
            .plugins
            .iter()
            .filter(|plugin| plugin.status == PluginStatus::Running)
            .flat_map(|plugin| plugin.fences.iter().map(move |fence| (fence.lang.trim().to_ascii_lowercase(), plugin.id.clone())))
            .filter(|(lang, _)| !lang.is_empty())
            .collect();
        let (session, weak, asyncly) = (self.session.clone(), cx.entity().downgrade(), cx.to_async());
        crate::chat_ui::visual::fence::install(
            langs,
            Rc::new(move |ask: crate::chat_ui::visual::fence::Ask| {
                let id = ask.id;
                session.request(&Request::PluginFence { plugin: ask.plugin, lang: ask.lang, code: ask.code, id });
                // The plugin has a little while to answer: what is not drawn by then stays what it was written as.
                let weak = weak.clone();
                asyncly
                    .spawn(async move |cx| {
                        cx.background_executor().timer(crate::chat_ui::visual::fence::WAIT).await;
                        weak.update(cx, |this, cx| this.plugin_fence_due(id, cx)).ok();
                    })
                    .detach();
            }),
        );
    }

    /// The remembered tab at the right is one that is not there (its plugin is off, or gone): the files are shown, quietly.
    pub(super) fn plugin_tab_follow(&mut self, cx: &mut Context<Self>) {
        if self.files.card.view != card::View::Plugin {
            return;
        }
        let tabs = self.plugin_tabs();
        let listed = self.plugin_state.panels.listed;
        if !self.files.card.plugin.as_ref().is_some_and(|wanted| tab_stands(wanted, &tabs, listed)) {
            self.files.card.view = card::View::Files;
            self.files.card.plugin = None;
            self.touch(cx);
            cx.notify();
        }
    }

    /// Shows a plugin's panel at the right, as a tab: the panel is opened if it was shut.
    pub(super) fn plugin_panel_open(&mut self, plugin: &str, panel: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.plugin = Some((plugin.to_string(), panel.to_string()));
        self.card_open(card::View::Plugin, window, cx);
        self.touch(cx);
    }

    /// The server told what a plugin's panel shows now: the first news makes the panel's document and its view, and the rest are
    /// taken into the document in order; news that closes it takes it away.
    pub(super) fn plugin_surface_news(&mut self, plugin: &str, panel: &str, news: tsp::Native, window: &mut Window, cx: &mut Context<Self>) {
        let key = (plugin.to_string(), panel.to_string());
        if !tsp::panel::is_open(&news) {
            if self.plugin_state.panels.shown.remove(&key).is_some() {
                cx.notify();
            }
            return;
        }
        if !self.plugin_state.panels.shown.contains_key(&key) {
            let (theme, mono) = (self.theme, SharedString::from(self.config.font.family.clone()));
            let doc = cx.new(|_| PanelDoc::default());
            let view = cx.new(|cx| TspView::for_plugin(doc.clone(), theme, mono, cx));
            let (plugin, panel) = key.clone();
            let hears = cx.subscribe_in(&view, window, move |this, _, event: &TspEvent, window, cx| this.plugin_panel_event(&plugin, &panel, event, window, cx));
            self.plugin_state.panels.shown.insert(key.clone(), Panel { doc, view, _hears: hears });
        }
        if let Some(held) = self.plugin_state.panels.shown.get(&key) {
            held.doc.update(cx, |doc, cx| doc.apply(&news, cx));
        }
        cx.notify();
    }

    /// What the person did in a panel goes to its plugin and nowhere else; a click that no field took gives the keyboard back to the pane.
    fn plugin_panel_event(&mut self, plugin: &str, panel: &str, event: &TspEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            TspEvent::Said(input) => {
                self.session.request(&Request::PluginInput { plugin: plugin.to_string(), panel: panel.to_string(), input: input.clone() });
            }
            TspEvent::GiveBack => self.focus_current(window, cx),
        }
    }

    /// Types, for a scripted run, into the field of a plugin's panel that has the keyboard: what is before a line break goes into it, and
    /// what follows Return is given back (`None` when no field of a panel has the keyboard).
    pub(super) fn plugin_type(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let views: Vec<Entity<TspView>> = self.plugin_state.panels.shown.values().map(|held| held.view.clone()).collect();
        views.into_iter().find_map(|view| view.update(cx, |view, cx| view.type_into_field(text, window, cx)))
    }

    /// The scheme of the window changed: the views of the panels are drawn in it.
    pub(super) fn plugin_dress(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        for held in self.plugin_state.panels.shown.values() {
            held.view.update(cx, |view, cx| view.set_theme(theme, cx));
        }
    }

    /// A plugin answered a block of the chat, or could not: the cards that waited for it are drawn again.
    pub(super) fn plugin_fence_answer(&mut self, id: u64, doc: Option<tsp::Native>, error: Option<String>, cx: &mut Context<Self>) {
        let watching = crate::chat_ui::visual::fence::answered(id, doc, error);
        crate::chat_ui::visual::fence::remeasure(watching, cx);
    }

    /// The little while that a plugin has to answer a block of the chat is over.
    fn plugin_fence_due(&mut self, id: u64, cx: &mut Context<Self>) {
        let watching = crate::chat_ui::visual::fence::expired(id);
        crate::chat_ui::visual::fence::remeasure(watching, cx);
    }

    // ---- the tab -----------------------------------------------------------------------------------------------------

    /// The segments that follow Files and Changes in the switch: `shown` tabs of plugins, and an ellipsis with the rest behind it.
    pub(super) fn plugin_segments(&self, shown: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let tabs = self.plugin_tabs();
        let shown = shown.min(tabs.len());
        let current = self.plugin_current();
        let mut out: Vec<AnyElement> = Vec::new();
        for (at, tab) in tabs.iter().enumerate().take(shown) {
            let on = current == Some((tab.plugin.as_str(), tab.panel.as_str()));
            let (plugin, panel, name) = (tab.plugin.clone(), tab.panel.clone(), tab.probe());
            out.push(
                probe::named(
                    controls::segment(("card-plugin", at), SharedString::from(tab.shown()), on, theme)
                        .px(px(10.0))
                        .justify_center()
                        .text_size(px(12.0))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.plugin_panel_open(&plugin, &panel, window, cx))),
                    move || name,
                )
                .into_any_element(),
            );
        }
        let behind: Vec<PluginTab> = tabs[shown..].to_vec();
        if !behind.is_empty() {
            let on = behind.iter().any(|tab| current == Some((tab.plugin.as_str(), tab.panel.as_str())));
            out.push(
                probe::named(
                    controls::segment("card-plugin-more", "\u{2026}", on, theme)
                        .px(px(10.0))
                        .justify_center()
                        .text_size(px(12.0))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.plugin_tabs_menu(&behind, event.position(), window, cx))),
                    || "card-plugin-more".to_string(),
                )
                .into_any_element(),
            );
        }
        out
    }

    /// The tabs that do not stand in the switch, as a menu under it.
    fn plugin_tabs_menu(&mut self, behind: &[PluginTab], at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let behind = behind.to_vec();
        let current = self.plugin_current().map(|(plugin, panel)| (plugin.to_string(), panel.to_string()));
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(200.0));
            for tab in behind.iter().cloned() {
                let this = this.clone();
                let on = current.as_ref().is_some_and(|(plugin, panel)| *plugin == tab.plugin && *panel == tab.panel);
                let name = format!("card-plugin-menu-{}-{}", tab.plugin, tab.panel);
                let label = SharedString::from(tab.title.clone());
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let name = name.clone();
                        let look = controls::MenuLook { icon: on.then_some(assets::CHECK), keys: None, ..Default::default() };
                        probe::named(controls::menu_line(label.clone(), look, true, theme), move || name)
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.sidebar.menu = None;
                            this.focus_current(window, cx);
                            this.plugin_panel_open(&tab.plugin, &tab.panel, window, cx);
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let at = gpui_kit::point(at.x - px(12.0), at.y + px(14.0));
        self.show_tab_menu("plugin-tabs-menu", None, at, popup, window, cx);
    }

    /// The body of the panel at the right while a plugin's tab is shown: its document; a quiet line while it has none; and for a plugin
    /// that failed, how, with a button to start it again, and not the document it had, dimmed.
    pub(super) fn plugin_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some((plugin, panel)) = self.files.card.plugin.clone() else { return div().into_any_element() };
        let summary = self.plugins.iter().find(|known| known.id == plugin);
        let name = summary.map_or(plugin.clone(), |known| shown_name(known).to_string());
        let body: AnyElement = match summary.map(|known| &known.status) {
            Some(PluginStatus::Failed(reason)) => {
                let id = plugin.clone();
                let why = Why::said(reason, SharedString::from(self.config.font.family.clone()));
                let reload = Way::new(
                    "plugin-panel-reload",
                    "Reload",
                    cx.listener(move |this, _: &ClickEvent, window, cx| this.plugin_do(PluginDo::Reload(id.clone()), window, cx)),
                );
                StateBlock::failed(Room::Panel, format!("{name} stopped"), why, reload, &theme).into_any_element()
            }
            _ => match self.plugin_state.panels.shown.get(&(plugin.clone(), panel.clone())) {
                Some(held) => div().size_full().child(held.view.clone()).into_any_element(),
                None => state_block(Phase::Loading, Room::Panel, format!("Waiting for {name}\u{2026}"), &theme).into_any_element(),
            },
        };
        let label = format!("plugin-panel-{plugin}-{panel}");
        probe::named(div().id(SharedString::from(label.clone())).relative().flex_1().min_h_0().flex().flex_col().child(body), move || label).into_any_element()
    }

    /// What the panel at the right says of itself to a script while a plugin's tab is shown.
    pub(super) fn plugin_panel_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some((plugin, panel)) = self.files.card.plugin.as_ref() else { return };
        out.push_str(&format!("card plugin: {plugin}/{panel}\n"));
        match self.plugin_state.panels.shown.get(&(plugin.clone(), panel.clone())) {
            Some(held) => out.push_str(&format!("plugin panel: {}", tsp::panel::describe(held.doc.read(cx).doc()))),
            None => out.push_str("plugin panel: no document\n"),
        }
    }

    /// The tabs and the panels, as a script reads them.
    pub(super) fn plugin_tabs_report(&self, out: &mut String) {
        let tabs = self.plugin_tabs();
        for tab in &tabs {
            out.push_str(&format!("plugin tab: {}/{} \"{}\"\n", tab.plugin, tab.panel, tab.title));
        }
        for (plugin, panel) in self.plugin_state.panels.shown.keys() {
            out.push_str(&format!("plugin panel held: {plugin}/{panel}\n"));
        }
    }
}

/// The entries of the one search that open a plugin's panel, for the plugins that are running.
pub(crate) fn panel_entries(plugins: &[PluginSummary]) -> Vec<Entry> {
    plugins
        .iter()
        .filter(|plugin| plugin.status == PluginStatus::Running)
        .flat_map(|plugin| plugin.panels.iter().map(move |panel| Entry::plugin_panel(&plugin.id, shown_name(plugin), panel)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_proto::PluginPanelSpec;

    fn plugin(id: &str, status: PluginStatus, panels: &[(&str, &str)]) -> PluginSummary {
        PluginSummary {
            id: id.to_string(),
            name: format!("Name of {id}"),
            status,
            panels: panels.iter().map(|(panel, title)| PluginPanelSpec { id: panel.to_string(), title: title.to_string() }).collect(),
            ..PluginSummary::default()
        }
    }

    #[test]
    fn the_tabs_are_the_panels_of_plugins_that_run_or_failed_in_the_order_of_the_list_and_of_each_manifest() {
        let plugins = [
            plugin("one", PluginStatus::Running, &[("prs", "PRs"), ("issues", "Issues")]),
            plugin("off", PluginStatus::Off, &[("hidden", "Hidden")]),
            plugin("two", PluginStatus::Failed("exited".into()), &[("only", "Only")]),
            plugin("none", PluginStatus::Running, &[]),
        ];
        let tabs = tabs_of(&plugins);
        let names: Vec<(&str, &str, &str)> = tabs.iter().map(|tab| (tab.plugin.as_str(), tab.panel.as_str(), tab.title.as_str())).collect();
        // A plugin with one panel names its tab by itself; with more, each panel is named by its own title.
        assert_eq!(names, [("one", "prs", "PRs"), ("one", "issues", "Issues"), ("two", "only", "Name of two")]);
        assert_eq!(tabs[0].probe(), "card-plugin-one-prs");
    }

    #[test]
    fn two_tabs_stand_in_the_switch_and_the_third_and_the_rest_are_behind_the_ellipsis() {
        let tab = |panel: &str| PluginTab { plugin: "p".into(), panel: panel.into(), title: panel.to_uppercase() };
        let three = [tab("a"), tab("b"), tab("c")];
        assert_eq!(tabs_in_switch(1000.0, &three), TABS_IN_SWITCH);
        assert_eq!(tabs_in_switch(1000.0, &three[..2]), 2);
        assert_eq!(tabs_in_switch(1000.0, &three[..1]), 1);
        assert_eq!(tabs_in_switch(1000.0, &[]), 0);
        // The ellipsis has its room: where one tab and the ellipsis fit, three tabs have one inside and two behind, and two tabs have both.
        let one_and_more = card::HEAD_BARE + tab_room(&three[0]) + TAB_MORE + 0.5;
        assert_eq!(tabs_in_switch(one_and_more, &three), 1);
        assert_eq!(tabs_in_switch(one_and_more, &three[..2]), 2);
        assert!(switch_extra(&three, 1) > switch_extra(&three[..1], 1));
    }

    #[test]
    fn a_narrow_panel_keeps_all_the_tabs_behind_the_ellipsis_and_never_loses_one() {
        let tab = |panel: &str| PluginTab { plugin: "p".into(), panel: panel.into(), title: panel.to_string() };
        let tabs = [tab("alpha"), tab("beta")];
        let narrow = card::HEAD_BARE + 10.0;
        assert_eq!(tabs_in_switch(narrow, &tabs), 0);
        assert_eq!(switch_extra(&tabs, 0), TAB_MORE);
        // At each width the tabs inside and behind are all of them.
        for width in (0..60).map(|step| 150.0 + step as f32 * 10.0) {
            let inside = tabs_in_switch(width, &tabs);
            assert!(inside <= tabs.len() && inside <= TABS_IN_SWITCH);
        }
    }

    #[test]
    fn a_remembered_tab_that_is_gone_falls_back_but_only_once_the_server_has_said_what_there_is() {
        let wanted = ("one".to_string(), "prs".to_string());
        let there = [PluginTab { plugin: "one".into(), panel: "prs".into(), title: "PRs".into() }];
        assert!(tab_stands(&wanted, &[], false), "nothing is known yet: the memory is kept");
        assert!(tab_stands(&wanted, &there, true));
        assert!(!tab_stands(&wanted, &[], true), "the plugin is gone: the files are shown");
        let other = [PluginTab { plugin: "one".into(), panel: "issues".into(), title: "Issues".into() }];
        assert!(!tab_stands(&wanted, &other, true));
    }

    #[test]
    fn a_tab_is_written_in_the_layout_as_plugin_id_panel_and_read_back_and_nothing_else_is_one() {
        assert_eq!(saved_of_tab("one", "prs"), "plugin:one:prs");
        assert_eq!(tab_of_saved("plugin:one:prs"), Some(("one".to_string(), "prs".to_string())));
        for other in ["changes", "files", "plugin:", "plugin:one", "plugin::prs", "plugin:one:", "plugin:a:b:c", ""] {
            assert_eq!(tab_of_saved(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_palette_opens_the_panels_of_running_plugins_only() {
        let plugins = [
            plugin("one", PluginStatus::Running, &[("prs", "PRs")]),
            plugin("off", PluginStatus::Off, &[("hidden", "Hidden")]),
        ];
        let rows = panel_entries(&plugins);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Open PRs panel");
        assert_eq!(rows[0].choice, Choice::PluginPanel { plugin: "one".into(), panel: "prs".into() });
    }
}
