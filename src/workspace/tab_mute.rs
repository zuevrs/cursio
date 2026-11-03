//! A tab that is muted (`build129`, t3, b676; Rex has `Mute Notifications` for one session).

use super::*;

impl Workspace {
    /// Whether the tab is muted.
    pub(super) fn tab_muted(&self, _tab: u64) -> bool {
        false
    }

    /// Whether what the pane would tell the system is held back.
    pub(crate) fn pane_muted(&self, _pane: PaneId) -> bool {
        false
    }

    /// Mutes the tab, or lets it speak again.
    pub(super) fn set_tab_muted(&mut self, _tab: u64, _on: bool, _cx: &mut Context<Self>) {}

    /// The numbers of the panes of the muted tabs, for the layout.
    pub(super) fn muted_saved(&self) -> Vec<u32> {
        Vec::new()
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// Mutes or lets speak the tab that holds `pane`, as its menu does (the shell's tests cannot reach the tabs).
    pub(crate) fn mute_tab_of_pane_for_test(&mut self, pane: PaneId, on: bool, cx: &mut Context<Self>) {
        let tab = self.tabs.iter().find(|tab| tab.root.leaves().contains(&pane)).expect("the pane has a tab").id;
        self.set_tab_muted(tab, on, cx);
    }
}
