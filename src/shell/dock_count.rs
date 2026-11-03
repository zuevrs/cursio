//! The number on the Dock icon: the Badge cells of the notification grid asked of what the queue and the tabs hold (`config::grid::dock_number`;
//! `build105` and `build106`, joined by `fix163`). The rules of the label itself (none while the window is in front, none with the badge off,
//! `99+`) stay `notify::dock_label`'s; this is only the number that goes into it.

use super::*;
use crate::config::grid;

impl Shell {
    /// How many the Dock icon (and the menu bar icon over a full-screen app) is to say while the window is away. What asks comes from the queue,
    /// which sees every computer and counts one ask once (leaving out the asks of a muted tab, `workspace/tab_mute.rs`); the tabs are read only when a cell other than Needs you speaks (`dock_badge_counts =
    /// "waiting_and_done"` turns two on), so a person who touched neither the choice nor the grid meets the same cheap code as before.
    pub(super) fn dock_number(&self, window_active: bool, cx: &App) -> usize {
        let (notifications, dock) = (&self.config.notifications, self.config.dock());
        let mut standing = grid::Standing::asking(self.counted_asks(cx));
        if grid::counts_the_tabs(notifications, dock) {
            standing = standing.plus(self.tab_standing(window_active, cx));
        }
        grid::dock_number(&standing, notifications, dock)
    }

    /// Whether the number on the Dock follows the standing of the tabs, so that a change of a tab asks for it to be counted again.
    pub(super) fn dock_follows_the_tabs(&self) -> bool {
        grid::counts_the_tabs(&self.config.notifications, self.config.dock())
    }

    /// What the tabs of every computer that is open hold. A computer that is watched and not asked again shows what it was (`rail_agents` skips
    /// it for the same reason): its tabs are not counted from there.
    fn tab_standing(&self, window_active: bool, cx: &App) -> grid::Standing {
        self.list
            .iter()
            .filter(|machine| !(machine.spec.is_some() && self.is_polled(&machine.name, cx)))
            .filter_map(|machine| match &machine.slot {
                Slot::Ready { workspace, .. } => Some(workspace.read(cx).dock_standing(window_active, cx)),
                _ => None,
            })
            .fold(grid::Standing::default(), grid::Standing::plus)
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "dock_count/tests.rs"]
mod tests;
