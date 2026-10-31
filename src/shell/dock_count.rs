//! The number on the Dock icon (`build105`, t3): the asks, and with `dock_badge_counts = waiting_and_done` the tabs whose agent ended while
//! nobody looked and that nobody has looked at since. The rules of the label itself (none while the window is in front, none with the badge
//! off, `99+`) stay `notify::dock_label`'s; this is only the number that goes into it.

use super::*;
use crate::config::DockCounts;

impl Shell {
    /// How many the Dock icon (and the menu bar icon over a full-screen app) is to say while the window is away. With the default it is the
    /// asks that wait and nothing else is looked at, so a person who did not choose the second count meets the same code as before.
    pub(super) fn dock_number(&self, window_active: bool, cx: &App) -> usize {
        let counts = self.config.dock_badge_counts();
        let done = if counts == DockCounts::Waiting { 0 } else { self.unseen_done_tabs(window_active, cx) };
        notify::dock_count(self.asks.count(), done, counts)
    }

    /// The tabs of every computer that is open, each with an agent that finished or failed and was not looked at since. A computer that is
    /// watched and not asked again shows what it was (`rail_agents` skips it for the same reason): its tabs are not counted from there.
    fn unseen_done_tabs(&self, window_active: bool, cx: &App) -> usize {
        self.list
            .iter()
            .filter(|machine| !(machine.spec.is_some() && self.is_polled(&machine.name, cx)))
            .filter_map(|machine| match &machine.slot {
                Slot::Ready { workspace, .. } => Some(workspace.read(cx).unseen_done_tabs(window_active, cx)),
                _ => None,
            })
            .fold(0usize, usize::saturating_add)
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "dock_count/tests.rs"]
mod tests;

