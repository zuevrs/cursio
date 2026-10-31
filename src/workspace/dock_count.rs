//! The tabs that the number on the Dock icon adds to the asks when the person chose `dock_badge_counts = waiting_and_done` (`build105`, t3).
//!
//! A tab counts when an agent in it finished or failed while nobody was looking at that pane (`attend` marked the pane: `PaneEntry::attention`)
//! and nobody has looked at it since: looking at the pane clears the mark, and so does the agent going back to work. The mark is the window's
//! one answer to "has this been seen", so the badge reads it and keeps no list of its own. A tab that is being looked at now never counts,
//! whatever its mark says, and a tab counts once however many of its panes ended.

use super::*;

impl Workspace {
    /// How many tabs here hold an agent that ended its turn, or failed, and that nobody has looked at since. `window_active` is whether the
    /// window is in front: the tab it shows then is the one being looked at, and does not count.
    pub fn unseen_done_tabs(&self, window_active: bool, cx: &gpui_kit::App) -> usize {
        self.tabs
            .iter()
            .enumerate()
            .filter(|(index, tab)| {
                let looked_at = window_active && self.in_front && *index == self.active;
                !looked_at && tab.root.leaves().into_iter().any(|id| self.ended_unseen(id, cx))
            })
            .count()
    }

    /// Whether the agent of this pane finished or failed and the mark that says nobody has looked at it since is still on. An agent that
    /// asks is not here (the asks are counted by the queue), nor is a program that is no agent (it has no word of how it stands).
    fn ended_unseen(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| {
            pane.attention
                && pane
                    .terminal
                    .read(cx)
                    .status
                    .as_ref()
                    .is_some_and(|status| matches!(notify::agent_kind(status.state), Some(Kind::Finished | Kind::Failed)))
        })
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "dock_count/tests.rs"]
mod tests;
