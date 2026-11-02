//! The number on the Dock icon, counted from the notification grid's Badge column (`config::grid`, `build106`).
//!
//! What asks for the user is counted from the queue (once each, as it always was); what is at work, what failed and what finished are
//! counted from the tabs, and only for the states whose cell is on, so that a person who never touched the grid costs the window nothing.

use super::*;
use crate::config::grid;

impl Shell {
    /// How the agents of every computer that is open stand, as the tabs mark them (what asks, what failed and was not seen, what finished
    /// and was not seen, what works).
    fn tab_standing(&self, cx: &App) -> grid::Standing {
        let mut standing = grid::Standing::default();
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                standing = standing.plus(workspace.read(cx).standing(cx));
            }
        }
        standing
    }

    /// The number that the Dock icon carries while the window is away: the agents of each state whose Badge cell speaks, once each. Asks come
    /// from the queue, which sees every computer and counts one ask once; the other states come from the tabs. Nothing when the Dock's own
    /// switch is off.
    pub(super) fn grid_dock_number(&self, cx: &App) -> usize {
        let notifications = &self.config.notifications;
        let dock_badge = self.config.dock_badge();
        let mut standing = grid::Standing { needs: self.asks.count(), ..grid::Standing::default() };
        if grid::counts_the_tabs(notifications, dock_badge) {
            let tabs = self.tab_standing(cx);
            standing = grid::Standing { working: tabs.working, error: tabs.error, done: tabs.done, ..standing };
        }
        grid::dock_number(standing, notifications, dock_badge)
    }

    /// Whether the number on the Dock follows the standing of the tabs, so that a change of a tab asks for it to be counted again.
    pub(super) fn dock_follows_the_tabs(&self) -> bool {
        grid::counts_the_tabs(&self.config.notifications, self.config.dock_badge())
    }
}
