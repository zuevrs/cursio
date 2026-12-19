//! A tab that is muted (`build129`, t3, b676; Rex has `Mute Notifications` for one session). What a muted tab would tell the system while the
//! window is away, a banner and a sound, is held back, and so is the number that it adds to the Dock icon. What it says of itself in the window
//! stays as it was: the dot on its chip, its place in the rail and the card of its agent, and the small hop of its icon. A little crossed bell on
//! the chip or the row says that it is muted, the way a pin says that a tab is pinned.
//!
//! The window knows a tab by an id that is made when the tab is, and that is not the same from one start to the next, so the layout keeps the
//! numbers of the panes of the muted tabs (`State::muted`, which stands or falls with `tabs`): a tab that is made again from its saved panes is
//! muted again if any of them is named. A tab that is closed is forgotten with its id, and one that is brought back from the list of the closed
//! ones comes back as a tab that speaks.

use super::*;
use std::collections::BTreeSet;

/// What the bell on a muted tab says when it is rested on, and what the compact chip of a pinned tab adds to its own tip.
pub(super) const MUTED_TIP: &str = tr_const!("Muted: no banner, sound or Dock number");

/// The tabs that are muted, by the id that each has while the window is open.
#[derive(Debug, Default)]
pub(super) struct Muted {
    tabs: BTreeSet<u64>,
}

impl Muted {
    /// Whether the tab is muted.
    pub(super) fn is(&self, tab: u64) -> bool {
        self.tabs.contains(&tab)
    }

    /// Whether no tab is muted, which is what nearly every window has: the paths that ask about a pane stop here first.
    pub(super) fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Mutes the tab, or lets it speak again. Whether that changed anything.
    pub(super) fn set(&mut self, tab: u64, on: bool) -> bool {
        if on { self.tabs.insert(tab) } else { self.tabs.remove(&tab) }
    }

    /// Mutes every one of `tabs`, or lets every one of them speak again (the menu of the chosen tabs does it for the lot, `tab_group.rs`). Whether any of them changed.
    pub(super) fn set_all(&mut self, tabs: &[u64], on: bool) -> bool {
        tabs.iter().fold(false, |changed, tab| self.set(*tab, on) | changed)
    }

    /// Whether every one of `tabs` is muted: the line of the menu of a group then lets them speak again, and in any other case it mutes them all. No tabs at all are not "all muted".
    pub(super) fn all(&self, tabs: &[u64]) -> bool {
        !tabs.is_empty() && tabs.iter().all(|tab| self.is(*tab))
    }

    /// Lets go of the tabs that the window does not have any more: `alive` says which it has.
    pub(super) fn forget_gone(&mut self, alive: impl Fn(u64) -> bool) {
        self.tabs.retain(|tab| alive(*tab));
    }
}

impl Workspace {
    /// Whether what the pane would tell the system is held back: the tab that holds it (as a tile or as a float over it) is muted. A pane in the
    /// pile belongs to no tab and speaks. This is the one question that the places that tell the system ask first (`attend`, `work_began`, the
    /// reset of a limit, and, for the asks and the Dock number, the shell).
    pub(crate) fn pane_muted(&self, pane: PaneId) -> bool {
        !self.muted.is_empty() && self.tabs.iter().any(|tab| self.muted.is(tab.id) && self.float.holds(tab, pane))
    }

    /// Mutes the tab, or lets it speak again (the line of its menu). A muted tab is not told late when it is let speak again: what was held
    /// back stays held back, and what happens after is told as it is for any tab.
    pub(super) fn set_tab_muted(&mut self, tab: u64, on: bool, cx: &mut Context<Self>) {
        if !self.tabs.iter().any(|candidate| candidate.id == tab) {
            return;
        }
        if self.muted.set(tab, on) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// Mutes the tabs with these ids, or lets them all speak again, as one step (the line `Mute N tabs` of the menu of the chosen tabs): the layout is told once, and only when a tab changed.
    pub(super) fn set_tabs_muted(&mut self, tabs: &[u64], on: bool, cx: &mut Context<Self>) {
        let here: Vec<u64> = tabs.iter().copied().filter(|tab| self.tabs.iter().any(|candidate| candidate.id == *tab)).collect();
        if self.muted.set_all(&here, on) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// The numbers of the panes of the muted tabs, for the layout.
    pub(super) fn muted_saved(&self) -> Vec<u32> {
        let mut panes: Vec<u32> = self.tabs.iter().filter(|tab| self.muted.is(tab.id)).flat_map(|tab| self.float.panes(tab)).collect();
        panes.extend(self.tabs_away().into_iter().filter(|(tab, _)| self.muted.is(*tab)).map(|(_, pane)| pane));
        panes.sort_unstable();
        panes.dedup();
        panes
    }

    /// The tabs that a restored layout names by their panes are muted again. `saved` are the numbers of the layout and `panes` the saved numbers
    /// of the panes that the tab came back with.
    pub(super) fn mute_restored(&mut self, tab: u64, panes: &[u32], saved: &[u32]) {
        if panes.iter().any(|pane| saved.contains(pane)) {
            self.muted.set(tab, true);
        }
    }

    /// The tabs that are not there any more (closed, moved into another tab) are let go of; a tab that two compared panes will go back to is not gone.
    pub(super) fn forget_gone_muted(&mut self) {
        if !self.muted.is_empty() {
            let alive: Vec<u64> = self.tabs.iter().map(|tab| tab.id).chain(self.tabs_away().into_iter().map(|(tab, _)| tab)).collect();
            self.muted.forget_gone(|id| alive.contains(&id));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_muted_until_it_is_let_speak_again_and_a_second_word_changes_nothing() {
        let mut muted = Muted::default();
        assert!(muted.is_empty() && !muted.is(4));
        assert!(muted.set(4, true), "the first word changes it");
        assert!(!muted.set(4, true), "the same word again changes nothing");
        assert!(muted.is(4) && !muted.is(5) && !muted.is_empty());
        assert!(muted.set(4, false));
        assert!(!muted.set(4, false), "a tab that speaks is let speak and nothing changes");
        assert!(muted.is_empty());
    }

    #[test]
    fn a_group_is_muted_or_let_speak_in_one_step_and_the_line_that_lets_it_speak_is_for_a_group_that_is_all_muted() {
        let mut muted = Muted::default();
        assert!(!muted.all(&[]), "no tabs at all are not all muted");
        assert!(!muted.all(&[1, 2, 3]));
        assert!(muted.set(2, true));
        assert!(!muted.all(&[1, 2, 3]), "one of three muted: the line mutes the other two");
        assert!(muted.set_all(&[1, 2, 3], true), "the two that spoke are muted now");
        assert!(muted.all(&[1, 2, 3]) && muted.is(1) && muted.is(3));
        assert!(!muted.set_all(&[1, 2, 3], true), "the same word again changes nothing");
        assert!(muted.set(9, true));
        assert!(muted.set_all(&[1, 2, 3], false), "all three speak again");
        assert!(!muted.is(1) && !muted.is(2) && !muted.is(3), "the three are let speak");
        assert!(muted.is(9), "and a tab that was not in the group stays muted");
        assert!(!muted.set_all(&[1, 2, 3], false), "and again changes nothing");
    }

    #[test]
    fn the_tabs_that_the_window_no_longer_has_are_forgotten_and_the_others_stay() {
        let mut muted = Muted::default();
        for tab in [1, 2, 3] {
            muted.set(tab, true);
        }
        muted.forget_gone(|tab| tab != 2);
        assert!(muted.is(1) && !muted.is(2) && muted.is(3));
    }
}
