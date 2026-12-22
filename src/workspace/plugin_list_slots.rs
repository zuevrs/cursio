//! What other plugins add to the rows of a plugin's list at the side, in the room that the list leaves for them: an icon at the end of the title's line of each row, and a line in the menu of a row.
//!
//! Two choices stand before anything is drawn, and both are a person's. The list's author says what room its rows have (`slots` of its `[[sidebar_lists]]`: `icon`, `menu`), and a person puts a plugin
//! into the plugin lists on that plugin's own card in Settings (`[plugin.ID] sidebar_add_on = true`, which nothing but Settings writes). A list that leaves no room is given nothing, and a plugin that
//! was not put in fills no room, so turning a plugin on never changes a list.
//!
//! An add-on gives nothing to the list and is asked nothing by it: what is drawn is what the plugin already put in the two places that the window draws for every plugin (`plugin_places.rs`), its
//! chip beside the title of a pane's head (`pane.chip`, whose icon is the icon here) and its item in the menu of a pane's head (`pane.menu`, the line here). No code runs for it in this file, and a
//! press runs the add-on's own command for the pane of the row, as the same chip and item do in a head. The list's document is not read or changed: the rows, their order and the words of the list
//! are what its author made them, with or without the add-ons.
//!
//! Each add-on stands on its own. A plugin that is off, failed, waits for approval or was taken away is no icon and no line, one that put nothing in a place has nothing there, and a chip with no
//! icon is no icon: what the others give, and the list, are the same in the frame that one of them fails and in the frame before it.

use super::plugin_places::{PlaceView, Places, item_view_of, view_of};
use super::*;
use crate::design::{self, Form, Shaped};
use crate::plugin_host::sidebar_list::{self, Spec};
use crate::plugin_proto::{PLACE_PANE_CHIP, PLACE_PANE_MENU, PluginStatus, PluginSummary};

use super::plugins::chip_ink;

/// What the add-ons fill, ready to be drawn: the icons that a row wears, and the lines that its menu has, in the order of the plugins.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Slots {
    pub(super) icons: Vec<PlaceView>,
    pub(super) items: Vec<PlaceView>,
}

/// One line that an add-on has in the menu of a row.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MenuLine {
    /// The words, with the plugin's name beside them (`Run the tests \u{b7} Tester`).
    pub(super) words: String,
    pub(super) plugin: String,
    /// The command that a press asks the plugin to run.
    pub(super) command: String,
    /// The picture before the words: the one the plugin gave, else a blank of the same width, so that the words stand where the words of the other lines of the menu stand.
    pub(super) icon: &'static str,
}

impl Slots {
    /// The lines for the menu of a row, in the order of the plugins.
    pub(super) fn menu_lines(&self) -> Vec<MenuLine> {
        self.items
            .iter()
            .filter_map(|view| match view.item_row()? {
                (words, _, pane_view::HeaderMenuDo::Plugin { plugin, action }, _) => Some(MenuLine { words, plugin, command: action, icon: view.icon.unwrap_or(crate::assets::BLANK) }),
                _ => None,
            })
            .collect()
    }
}

/// What the plugins in `opted` fill of the room that `list` leaves, `list` being a list of the plugin `owner`: the icons of the running ones that put an icon in the chip place, and the items of the
/// running ones that put a line with a command in the menu place, the first `MOST_ICONS` and `MOST_MENU_LINES` of them. The plugin that owns the list is never its own add-on: its words are
/// already in its document. Pure: it reads what the window holds and starts nothing.
pub(super) fn slots_of(plugins: &[PluginSummary], places: &Places, owner: &str, list: &Spec, opted: &[String]) -> Slots {
    let takes = |plugin: &&PluginSummary| plugin.id != owner && plugin.status == PluginStatus::Running && opted.contains(&plugin.id);
    let icons: Vec<PlaceView> = if list.has_slot(sidebar_list::SLOT_ICON) {
        plugins
            .iter()
            .filter(&takes)
            .filter_map(|plugin| places.chip(&plugin.id, PLACE_PANE_CHIP).and_then(|chip| view_of(plugin, chip)))
            .filter(|view| view.icon.is_some())
            .take(sidebar_list::MOST_ICONS)
            .collect()
    } else {
        Vec::new()
    };
    let items: Vec<PlaceView> = if list.has_slot(sidebar_list::SLOT_MENU) {
        plugins
            .iter()
            .filter(&takes)
            .filter_map(|plugin| places.chip(&plugin.id, PLACE_PANE_MENU).and_then(|chip| item_view_of(plugin, chip)))
            .take(sidebar_list::MOST_MENU_LINES)
            .collect()
    } else {
        Vec::new()
    };
    Slots { icons, items }
}

impl Workspace {
    /// What the add-ons fill in the rows of the list that the window draws now: nothing while the window's own list is drawn (the plugin's list failed, was not chosen, or is covered), nothing in a window
    /// of another Computer, and nothing from a list that names no room.
    pub(super) fn plugin_list_slots(&self, cx: &gpui_kit::App) -> Slots {
        if !self.plugin_list_stands(cx) {
            return Slots::default();
        }
        let Some(chosen) = self.plugin_side_chosen(cx) else { return Slots::default() };
        let list = self.plugins.iter().find(|plugin| plugin.id == chosen.plugin).and_then(|plugin| plugin.sidebar_lists.iter().find(|list| list.id == chosen.list));
        match list {
            Some(list) if !list.slots.is_empty() => slots_of(&self.plugins, &self.plugin_state.places, &chosen.plugin, list, &sidebar_list::add_ons(&self.config)),
            _ => Slots::default(),
        }
    }

    /// The icons of the add-ons for the row of the tab at `ix`, to stand at the end of its title's line: the small icon of the window's own controls in the ink of the chip's tone, a tooltip that says
    /// whose it is, and, where the chip has a command, a press that runs it for `pane` and does not open the Thread.
    pub(super) fn plugin_slot_icons(&self, ix: usize, pane: Option<PaneId>, slots: &Slots, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        slots
            .icons
            .iter()
            .enumerate()
            .filter_map(|(at, view)| {
                let icon = view.icon?;
                let ink = chip_ink(view.look, &theme);
                let (plugin, command) = (view.plugin.clone(), view.command.clone());
                let name = format!("plugin-slot-icon-{ix}-{}", view.plugin);
                let mark = div()
                    .id(("plugin-slot-icon", ix * sidebar_list::MOST_ICONS + at))
                    .flex_none()
                    .flex()
                    .items_center()
                    .p(px(2.0))
                    .shaped(Form::Chip)
                    .when(command.is_some(), |mark| crate::controls::fade_fill_with_press(mark.cursor_pointer(), quiet.hover).active(move |style| style.bg(quiet.pressed)))
                    .tooltip(widgets::tip_with(view.tip.clone(), tr_f!("Plugin \u{b7} {name}", name = view.plugin_name), theme))
                    .when_some(command.zip(pane), |mark, (command, pane)| {
                        mark.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.plugin_slot_icon_pressed(&plugin, &command, pane, cx);
                        }))
                    })
                    .child(glyph(icon, controls::ICON_SMALL, ink));
                Some(probe::named(mark, move || name.clone()).into_any_element())
            })
            .collect()
    }

    /// An icon that an add-on left in a row was pressed: the add-on is asked to run its command for `pane`. The press lands on what the last frame drew, and between that frame and the press a plugin can
    /// fail, be turned off or take its chip away, or the list can stop being drawn. So the icon is looked for again among those that the add-ons give now, by its plugin and its command, and when it is
    /// not there nobody is asked: not the plugin that went, and not a plugin for a row of a list that is not drawn any more.
    fn plugin_slot_icon_pressed(&mut self, plugin: &str, command: &str, pane: PaneId, cx: &mut Context<Self>) {
        let stands = self.plugin_list_slots(cx).icons.iter().any(|view| view.plugin == plugin && view.command.as_deref() == Some(command));
        if stands {
            self.run_plugin_command_in(plugin, command, Some(pane));
        }
        cx.notify();
    }

    /// A line of an add-on in the menu of a row was picked: the menu goes and the keyboard comes back to where it was, as for any line of that menu, and the add-on is asked to run its command for the
    /// pane that the row names, else the pane in front of the tab (the same pane that the icons of the row run theirs for). A menu stays open while the plugins go on, so the line is looked for again among the
    /// lines that the add-ons put in a row's menu now, by its plugin and its command, never by its words: when that add-on was taken away, turned off or failed, no longer gives the line, or the list that
    /// left the room is another, nobody is asked, neither a plugin that has the same words and the same command nor one that took the place.
    pub(super) fn tab_menu_add_on(&mut self, plugin: &str, command: &str, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let named = self.plugin_list_pane_of(tab, cx);
        let stands = self.plugin_list_slots(cx).menu_lines().iter().any(|line| line.plugin == plugin && line.command == command);
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let in_front = self.tabs.iter().find(|candidate| candidate.id == tab).map(|candidate| candidate.focused);
        if let Some(pane) = named.or(in_front).filter(|_| stands) {
            self.run_plugin_command_in(plugin, command, Some(pane));
        }
        cx.notify();
    }
}
