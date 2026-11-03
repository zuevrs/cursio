//! What the tabs of this window hold, for the number on the Dock icon (`config::grid::dock_number`; `build105` and `build106`, joined by
//! `fix163`).
//!
//! A tab holds a state when a pane in it wears that mark, as its own dot says: an agent at work, a failure that nobody has looked at, a finish
//! that nobody has looked at. What asks is left to the queue, which counts each ask once on every computer. The mark that says nobody has
//! looked is `PaneEntry::attention` (`attend` sets it while the pane is not watched; looking at the pane clears it, and so does the agent
//! going back to work): the window's one answer to "has this been seen", so the number reads it and keeps no list of its own. A tab counts once
//! however many of its panes hold a state, and a tab that is being looked at never counts, whatever its marks say, nor does a tab that is
//! muted (`tab_mute.rs`). A pane that is parked is a tab of its own for this.

use super::*;
use crate::config::grid::{Held, Standing};

impl Workspace {
    /// How many tabs of this window hold each state that a tab can hold (`Standing::asks` stays nothing: the queue counts what asks).
    /// `window_active` is whether the window is in front: the tab it shows then is the one being looked at, and does not count.
    pub fn dock_standing(&self, window_active: bool, cx: &gpui_kit::App) -> Standing {
        let agents = self.agents(cx);
        let mut standing = Standing::default();
        for (index, tab) in self.tabs.iter().enumerate() {
            let looked_at = window_active && self.in_front && index == self.active;
            // A muted tab adds nothing to the number, whatever its panes hold (`tab_mute.rs`); its dot is drawn as before.
            if !looked_at && !self.muted.is(tab.id) {
                standing.add_tab(self.held_by(&self.float.panes(tab), &agents));
            }
        }
        for pane in &self.parked_panes {
            standing.add_tab(self.held_by(&[*pane], &agents));
        }
        standing
    }

    /// The states that the panes `leaves` wear, as their tab would draw them (`Status::of` of the badge), before the grid's Mark column has said
    /// which dots are drawn: a person may keep the dot off a tab and still want the number on the Dock.
    fn held_by(&self, leaves: &[PaneId], agents: &[crate::rail::Agent]) -> Held {
        self.badges(leaves, agents).into_iter().fold(Held::NONE, |held, badge| match crate::mark::Status::of(badge.look, badge.unseen) {
            Some(status) => held.with(crate::notify::marks::state_of(status)),
            None => held,
        })
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "dock_count/tests.rs"]
mod tests;
