//! The choices on a plugin's card that put what it offers into the window: its list of Threads at the side, its sections of the Board, and, for a plugin that fills the places of the window, whether its
//! icon and menu line are added to the rows of a plugin's list.
//!
//! A plugin that registers a list (`[[sidebar_lists]]`) or sections (`[[board_sections]]`) only OFFERS them (`plugin_host::sidebar_list`, `plugin_host::board_sections`): nothing of it is shown until
//! the person picks it here, and the pick is this computer's own file (`Pick::SidebarList`, `Pick::BoardSections`), the keys of `[plugin.ID]` that the window reads and the plugin never writes. Turning
//! the plugin on does not choose them. Only one list can stand at the side, so choosing a list puts aside the one of another plugin that stood there; the sections of the Board are independent of each
//! other and of the list. The add-on switch is the same kind of choice (`Pick::SidebarAddOn`, `sidebar_add_on`): a plugin is in no list until it is switched on here.
//!
//! The rows have the shape of the rows of a plugin's own settings (`plugin_setting`): its words at the start and the control at the end, or under them in a narrow window.

use super::*;
use crate::plugin_host::{board_sections, registration, sidebar_list};
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary, shown};

/// What the row of the list says under its title while the plugin runs.
const LIST_ABOUT: &str = tr_const!("In place of the window's own list of Threads");

/// What the row says under its title while the plugin is off: the choice is kept, and takes hold when the plugin is turned on.
const OFF_ABOUT: &str = tr_const!("Takes hold while the plugin is on");

/// What a row of a section says under its title when the plugin says nothing of it.
const SECTION_ABOUT: &str = tr_const!("A section of the Board, beside the Board's own");

/// What the add-on row says under its title while the plugin runs.
const ADD_ON_ABOUT: &str = tr_const!("Its icon and menu line in another plugin's list of Threads, where it has room");

/// The name of the select of the lists, which a script calls it by: its chip is `select-plugin-sidebar-list`.
const LIST_SELECT: &str = "plugin-sidebar-list";

/// The choice of the list: the plugin, the id of its list (empty for the window's own), and the plugins whose list is put aside by it.
type ListPick = (String, String, Vec<String>);

impl SettingsView {
    /// The rows of the card of `plugin` for what it offers, in the order of the page: the list at the side, and then one switch for each section of the Board. None for a plugin that offers neither.
    pub(super) fn plugin_surface_rows(&self, plugin: &PluginSummary, stacked: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        if !plugin.sidebar_lists.is_empty() {
            rows.push(self.plugin_list_row(plugin, stacked, cx));
        }
        rows.extend(self.plugin_section_rows(plugin, stacked, cx));
        if Self::fills_places(plugin) {
            rows.push(self.plugin_add_on_row(plugin, stacked, cx));
        }
        rows
    }

    /// Whether `plugin` is code that may fill the places of the window (`pane.chip`, `pane.menu`): only such a plugin has something to add to the rows of a list.
    fn fills_places(plugin: &PluginSummary) -> bool {
        plugin.kind == PluginKind::Luau && plugin.capabilities.iter().any(|word| word == crate::plugin_host::places::PERMISSION)
    }

    /// Whether the card of `plugin` has a row for what it offers: the card opens even where the plugin declares no setting of its own.
    pub(super) fn offers_surfaces(plugin: &PluginSummary) -> bool {
        !plugin.sidebar_lists.is_empty() || !plugin.board_sections.is_empty() || Self::fills_places(plugin)
    }

    /// The row `Thread list`: the window's own list, and each list that the plugin offers, with the one that the file holds for this plugin chosen. A list that the file names and the plugin does not offer
    /// reads as the window's own, which is what the window draws then.
    fn plugin_list_row(&self, plugin: &PluginSummary, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let id = plugin.id.clone();
        let chosen = sidebar_list::chosen(&self.config);
        // The plugins that hold the side now, but this one: choosing here puts them aside, so that one list stands (the window uses the first of them if the file was written by hand with two).
        let others: Vec<String> = chosen.iter().filter(|held| held.plugin != id).map(|held| held.plugin.clone()).collect();
        let mine = chosen.iter().find(|held| held.plugin == id).map(|held| held.list.clone()).filter(|list| plugin.sidebar_lists.iter().any(|offered| &offered.id == list)).unwrap_or_default();
        let mut options: Vec<(SharedString, ListPick)> = vec![(SharedString::from(tr!("Standard")), (id.clone(), String::new(), Vec::new()))];
        options.extend(plugin.sidebar_lists.iter().map(|list| (SharedString::from(shown(&list.title, registration::TITLE_LETTERS)), (id.clone(), list.id.clone(), others.clone()))));
        let clears = if mine.is_empty() { Vec::new() } else { others.clone() };
        let current: ListPick = (id.clone(), mine.clone(), clears);
        let control = self.choices(LIST_SELECT, options, current, |(plugin, list, clear): ListPick| Pick::SidebarList { plugin, list, clear }, cx);
        // A list that the file chose for this plugin while another plugin's stands first is not drawn: said, so that a card that reads as chosen is not taken for what the window shows.
        let first = chosen.first().map(|held| held.plugin.as_str());
        let about = if !mine.is_empty() && first.is_some_and(|first| first != id) {
            tr_f!("Not in use: the list of {plugin} stands at the side", plugin = first.unwrap_or_default())
        } else if matches!(plugin.status, PluginStatus::Running) {
            tr!(LIST_ABOUT).to_string()
        } else {
            tr!(OFF_ABOUT).to_string()
        };
        surface_row(self.theme, tr!("Thread list").to_string(), Some(about), control, stacked)
    }

    /// The rows of the sections that the plugin offers for the Board: a switch for each, on while the file lists its id for this plugin.
    fn plugin_section_rows(&self, plugin: &PluginSummary, stacked: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let on_now: Vec<String> = board_sections::chosen(&self.config).into_iter().filter(|held| held.plugin == plugin.id).map(|held| held.section).collect();
        let running = matches!(plugin.status, PluginStatus::Running);
        let mut rows = Vec::new();
        for section in &plugin.board_sections {
            let on = on_now.iter().any(|word| *word == section.id);
            let name = format!("plugin-board-section-{}-{}", plugin.id, section.id);
            let (offered, listed, id, owner) = (plugin.board_sections.clone(), on_now.clone(), section.id.clone(), plugin.id.clone());
            let switched = self.switch_for(
                SharedString::from(name.clone()),
                name,
                on,
                move |now| Pick::BoardSections { plugin: owner.clone(), sections: board_sections::toggled(&offered, &listed, &id, now) },
                cx,
            );
            let about = if !section.description.trim().is_empty() {
                shown(section.description.trim(), registration::ABOUT_LETTERS)
            } else if running {
                tr!(SECTION_ABOUT).to_string()
            } else {
                tr!(OFF_ABOUT).to_string()
            };
            rows.push(surface_row(self.theme, shown(&section.title, registration::TITLE_LETTERS), Some(about), switched, stacked));
        }
        rows
    }

    /// The row `List add-on`: a switch that is on while the file puts this plugin into the plugin lists (`sidebar_add_on`). It is the person's choice and it is off until it is made; what the plugin adds is what
    /// it put in the places of the window, in the lists that leave room for it.
    fn plugin_add_on_row(&self, plugin: &PluginSummary, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let on = sidebar_list::add_ons(&self.config).iter().any(|id| *id == plugin.id);
        let name = format!("plugin-sidebar-add-on-{}", plugin.id);
        let owner = plugin.id.clone();
        let switched = self.switch_for(SharedString::from(name.clone()), name, on, move |now| Pick::SidebarAddOn { plugin: owner.clone(), on: now }, cx);
        let about = if matches!(plugin.status, PluginStatus::Running) { tr!(ADD_ON_ABOUT).to_string() } else { tr!(OFF_ABOUT).to_string() };
        surface_row(self.theme, tr!("List add-on").to_string(), Some(about), switched, stacked)
    }
}

/// One row of the card: the title and the line under it at the start, the control at the end while there is room, and under them where `stacked`.
fn surface_row(theme: Theme, title: String, about: Option<String>, control: impl IntoElement + 'static, stacked: bool) -> AnyElement {
    let words = div()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(title)))
        .children(about.filter(|about| !about.is_empty()).map(|about| div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(about))));
    if stacked {
        div().w_full().flex().flex_col().items_start().gap(px(controls::XS)).child(words.w_full()).child(control).into_any_element()
    } else {
        div().w_full().flex().items_center().gap(px(controls::MD)).child(words.flex_1()).child(control).into_any_element()
    }
}
