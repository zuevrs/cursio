//! How the panes of this window stand, counted by the marks they would wear, for the number on the Dock icon (`shell::dock`, the
//! notification grid's Badge column).

use super::*;
use crate::config::grid::Standing;

impl Workspace {
    /// How many panes stand in each state: what asks, what failed and has not been seen, what finished and has not been seen, and what is at
    /// work. It reads each pane as its tab does (`Status::of` of its badge), before the grid's Mark column has said which dots are drawn: a
    /// person may keep the dot off a tab and still want the number on the Dock. A pane that is parked counts as any other.
    pub fn standing(&self, cx: &gpui_kit::App) -> Standing {
        let leaves: Vec<PaneId> = self
            .tabs
            .iter()
            .flat_map(|tab| self.float.panes(tab))
            .chain(self.parked_panes.iter().copied())
            .collect();
        let agents = self.agents(cx);
        let mut standing = Standing::default();
        for badge in self.badges(&leaves, &agents) {
            if let Some(status) = crate::mark::Status::of(badge.look, badge.unseen) {
                standing.add(crate::notify::marks::state_of(status));
            }
        }
        standing
    }
}
