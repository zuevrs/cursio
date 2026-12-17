//! The sections that plugins add to the Board, as the window asks for them, keeps them and opens their rows (`overview/trays_sections.rs` draws them).
//!
//! A person who chose a section of a plugin (`[plugin.ID] board_sections = ["SECTION"]`, written by the plugin's card in Settings and nowhere else) has it in a band under the lanes of the Board for as
//! long as the Board is open and the plugin runs. The band is an addition: the lanes keep their place, their cards and their keys, and a section never takes the place of one or hides one (the lanes
//! are laid in the room that the band leaves). A Board that is shut asks nothing of anyone, and the list at the side is not asked while the Board is open, which covers it.
//!
//! What a plugin is told is what the Board shows, and no more: the Threads that have an agent in them in this window (the cards of the lanes), in the bounded picture that the list at the side is told
//! (`plugin_list::snapshot`): no transcript, no path, no command line, and the Threads of no other window or computer, so that no project's work reaches a plugin that the Board does not put in front of
//! the person. It is asked again only when that picture changes, one question at a time, and never once for each frame (`plugin_list::provider`). A row that names a pane brings that pane when it is pressed:
//! the Thread comes to the front, the Board goes away, and the pane has the keyboard.
//!
//! A section whose plugin fails (an error, a document that is not made as the guide says, no answer in time) is drawn as its heading with one quiet line that says why and `Try again`; the Board is what it was.

use std::collections::{HashMap, HashSet};

use super::plugin_list::{Frame, Place};
use super::*;
use crate::plugin_host::board_sections;
use crate::plugin_proto::PluginStatus;

/// The most sections that the Board draws under its lanes: the row of lanes is three wide, and so is the band. A person who chose more than that has the first three, in the order of the plugins and of
/// their lists.
pub(super) const MOST_SECTIONS: usize = 3;

impl Workspace {
    /// The sections of the Board that a person chose and that the Board can draw: the plugin is code of this computer that is not turned off and it offers the section. A section whose plugin does not run
    /// is drawn with a line that says so (`plugin_runs` tells which are asked). The sections of a window of another computer are not drawn, since the plugin's code is this computer's and the Threads
    /// there are that computer's.
    pub(super) fn plugin_board_places(&self) -> Vec<Place> {
        if self.machine.is_some() || self.config.plugin.is_empty() {
            return Vec::new();
        }
        board_sections::chosen(&self.config)
            .into_iter()
            .filter(|chosen| {
                self.plugins.iter().any(|plugin| {
                    plugin.id == chosen.plugin
                        && plugin.kind == crate::plugin_proto::PluginKind::Luau
                        && !matches!(plugin.status, PluginStatus::Off)
                        && plugin.board_sections.iter().any(|section| section.id == chosen.section)
                })
            })
            .take(MOST_SECTIONS)
            .map(|chosen| Place::Board { plugin: chosen.plugin, section: chosen.section })
            .collect()
    }

    /// Whether the plugin `id` runs, which is when it can be asked for anything.
    pub(super) fn plugin_runs(&self, id: &str) -> bool {
        self.plugins.iter().any(|plugin| plugin.id == id && plugin.status == PluginStatus::Running)
    }

    /// The Threads that the Board shows now: the tabs of this window that have an agent in them (`tab_has_agent`), as rows of the list at the side that the plugin's picture is made from.
    pub(super) fn plugin_board_frame(&self, cx: &gpui_kit::App) -> Frame {
        let agents = self.agents(cx);
        let rows: Vec<crate::sidebar::Row> =
            self.sidebar_rows(cx).into_iter().filter(|row| row.machine.is_none() && self.tab_has_agent(row.place, &agents, cx)).collect();
        let in_list: Vec<u64> = rows.iter().map(|row| row.tab).collect();
        let by_tab: HashMap<u64, usize> = rows.iter().enumerate().map(|(at, row)| (row.tab, at)).collect();
        let kept: HashSet<u64> = in_list.iter().copied().collect();
        Frame { rows, by_tab, in_list, kept, filtering: false }
    }

    /// The name of a section, as its plugin registered it: the heading of its tray on the Board.
    pub(super) fn plugin_board_title(&self, place: &Place) -> String {
        let Place::Board { plugin, section } = place else { return String::new() };
        self.plugins
            .iter()
            .find(|known| known.id == *plugin)
            .and_then(|known| known.board_sections.iter().find(|offered| offered.id == *section))
            .map(|offered| offered.title.clone())
            .unwrap_or_default()
    }

    /// The scroll of the well of a section, which is its own and lives as long as the window does.
    pub(super) fn plugin_board_scroll(&self, place: &Place) -> ScrollHandle {
        self.plugin_state.lists.board_scrolls.borrow_mut().entry(place.clone()).or_default().clone()
    }

    /// A row of a section was pressed: the Board goes away, the Thread comes to the front, and the pane that the row named has the keyboard (the exact jump), or the Thread's own front pane where it named none.
    /// A Thread that is gone since the Board was drawn is not opened: the Board stays as it is.
    pub(super) fn plugin_board_open(&mut self, tab: u64, pane: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == tab) else { return };
        self.end_overview();
        self.select_tab_at(ix, window, cx);
        match pane {
            Some(pane) => self.focus_pane(pane, window, cx),
            None => self.focus_current(window, cx),
        }
        cx.notify();
    }

    /// `Try again` on a section: its failure is forgotten and it is asked for as the Board stands.
    pub(super) fn plugin_board_try_again(&mut self, place: &Place, cx: &mut Context<Self>) {
        if let Some(provider) = self.plugin_state.lists.providers.get_mut(place) {
            provider.retry();
        }
        cx.notify();
    }
}
