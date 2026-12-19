//! What the list of tabs at the side keeps and reads for its sorts (`list_sort`): when each tab was first seen, how long nothing happened in it, and what the layout file keeps of both.
//! The order itself is the model's (`sidebar::places_by`, `sidebar::sorted`); the line that picks it is in the menu of the funnel (`sidebar.rs`).

use super::*;
use crate::config::{ListSort, ListTab};
use crate::sidebar as model;

impl Workspace {
    /// What the sorts and the sections of the list read of a tab: how long nothing happened in it, when it was first seen and the section it is in (`model::Kept`). `working` is whether an agent is at work in it, and `held` how
    /// long the look of its agent has held (an end, an ask, a failure) where it has one.
    pub(super) fn row_kept(&self, tab: u64, leaves: &[PaneId], working: bool, held: Option<u64>, cx: &gpui_kit::App) -> model::Kept {
        let updated = if working {
            Some(0)
        } else {
            held.or_else(|| leaves.iter().filter_map(|id| self.panes.get(id)).map(|pane| pane.terminal.read(cx).silent_for().as_secs()).min())
        };
        model::Kept { updated, opened: self.list.opened_of(tab), section: self.list.section_of(tab).map(str::to_string) }
    }

    /// The sort that the list is put in order by now: what the config says, except where the list is the one of what goes on in the order of what needs the person, which has its own
    /// order and is not sorted.
    pub(super) fn list_sort_now(&self) -> ListSort {
        if self.sidebar.activity && self.config.eye_group == crate::config::EyeGroup::NeedsYou { ListSort::Tabs } else { self.config.list_sort }
    }

    /// Notes the time each tab was first seen, once: what the sort `created` reads. A tab that came back from the layout file has its time from it (`list_restored`).
    pub(super) fn stamp_tabs(&mut self) {
        let now = crate::limits::now().max(0) as u64;
        for tab in &self.tabs {
            self.list.stamp(tab.id, now);
        }
    }

    /// The tabs that are not there any more (closed, moved into another tab) are let go of, as the muted ones are.
    pub(super) fn forget_gone_list(&mut self) {
        let alive: Vec<u64> = self.tabs.iter().map(|tab| tab.id).chain(self.tabs_away().into_iter().map(|(tab, _)| tab)).collect();
        self.list.forget_gone(|id| alive.contains(&id));
    }

    /// What the layout file keeps of the list: the names of the sections in their order, and each noted tab (its time, its section) by the numbers of its panes.
    pub(super) fn list_saved(&self) -> (Vec<String>, Vec<ListTab>) {
        let away = self.tabs_away();
        self.list.saved(|id| {
            let panes = self.tabs.iter().find(|tab| tab.id == id).map(|tab| self.float.panes(tab));
            panes.or_else(|| away.iter().find(|(tab, _)| *tab == id).map(|(_, pane)| vec![*pane])).unwrap_or_default()
        })
    }

    /// A tab that a restored layout names by its panes has its time again. `panes` are the saved numbers of the panes that the tab came back with.
    pub(super) fn list_restored(&mut self, tab: u64, panes: &[u32], saved: &[ListTab]) {
        self.list.restored(tab, panes, saved);
    }
}
