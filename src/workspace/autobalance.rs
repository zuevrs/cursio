//! Autobalance (`autobalance_panes`, item t1 of `build107_rex_p1a_panes_focus_and_fade`; Tern's "Autobalance splits: evenly resizes a tab's panes
//! whenever a pane is created or closed"). With the setting on, a tab whose number of tiled panes is not what it was at the last look is given even
//! shares (`Node::balance_unplaced`), and nothing else gives it any: a divider that a hand placed (a drag, the keys that move one) keeps its share through
//! every change of focus, a zoom, a rearrangement (the same panes, taken to another place) and a pane that opens or closes (b3441: Rex Beta's "dragged
//! dividers stay put"), and the others are evened as before. A double click on the divider and Equalize panes let it go (`Node::reset_ratio`, `Node::balance`).
//! With the setting off nothing here runs.
//!
//! The look is made in `Workspace::touch`, which every way of opening or closing a pane ends in (the key, the menu and the palette, a helper that
//! an agent started and that stands beside its parent, a pane that goes to another tab or is parked, a float that docks, a program that ended), so no
//! place that changes a tree has a line of its own to forget. A pane that takes the place of another one (an agent switched in its pane, a shell that
//! started anew) is not a pane that opens: the number is the same and the size the person gave the place stays.

use super::*;
use std::collections::HashMap;

/// How many tiled panes each tab had at the last look, by the tab's number (which does not change). It is the window's memory of a thing that the
/// tree does not keep: whether the tree has changed since it was last given even shares.
#[derive(Default)]
pub(super) struct Even {
    counts: HashMap<u64, usize>,
}

impl Even {
    /// The tabs that have no count yet are given theirs, and nothing is balanced for it: what a layout has when it comes (restored, or just made)
    /// is the person's, and the first pane that opens after it is the first one that is evened.
    pub(super) fn know(&mut self, tabs: &[Tab]) {
        for tab in tabs {
            self.counts.entry(tab.id).or_insert_with(|| tab.root.leaves().len());
        }
    }

    /// What the memory holds while the setting is off: nothing, so that a count from the time it was on is not read as a change when it is turned on
    /// again, after panes opened and closed that nobody asked to even.
    pub(super) fn forget(&mut self) {
        self.counts.clear();
    }

    /// The places (indexes of `tabs`) of the tabs whose number of tiled panes is not what it was at the last look, which is now this one. A tab
    /// that was not known yet is only remembered; one that is gone is forgotten.
    pub(super) fn changed(&mut self, tabs: &[Tab]) -> Vec<usize> {
        self.counts.retain(|id, _| tabs.iter().any(|tab| tab.id == *id));
        let mut changed = Vec::new();
        for (at, tab) in tabs.iter().enumerate() {
            let now = tab.root.leaves().len();
            if self.counts.insert(tab.id, now).is_some_and(|before| before != now) {
                changed.push(at);
            }
        }
        changed
    }
}

impl Workspace {
    /// Gives the tabs whose panes opened or closed since the last look even shares, when `autobalance_panes` is on, but for the dividers that a hand
    /// placed. A divider that is held while the tree under it changes is let go: its split may be another one now, and the drag would put the pointer's
    /// place into the wrong share.
    pub(super) fn keep_panes_even(&mut self) {
        if !self.config.autobalance_panes {
            self.even.forget();
            return;
        }
        for at in self.even.changed(&self.tabs) {
            self.tabs[at].root.balance_unplaced();
            if at == self.active {
                self.drag = None;
            }
        }
    }

    /// The tabs a frame is about to draw are known to the memory, so that a layout that was restored while the setting was on (or before it was
    /// turned on) is not evened by the first thing that happens to it.
    pub(super) fn know_panes_for_autobalance(&mut self) {
        if self.config.autobalance_panes {
            self.even.know(&self.tabs);
        } else {
            self.even.forget();
        }
    }
}
