//! What the strip and the vertical list draw on the tile of a pane that has no agent in it (build101 t1): the picture of the program that is
//! in front of the pane just now, the very tile that the head of the pane draws (`mark::head_tile`), and no longer the prompt for every one.
//!
//! `Workspace::badges` is asked by many places (the overview, the Board, the ring, the parked panes, the cards) and has no program to look at:
//! a badge is made of the pane's mark and of what the rail knows of agents. The strip and the list ask the pane's terminal for its program as
//! well. A tile that an agent or a person gave to the pane is kept, whatever runs in front: `head_tile` leaves it as it is.

use super::*;

impl Workspace {
    /// `badges`, with each tile that is only the prompt told by the program in front of its pane (the pane's own head says the same).
    pub(super) fn badges_told_by_program(&self, leaves: &[PaneId], agents: &[rail::Agent], cx: &gpui_kit::App) -> Vec<Badge> {
        let mut badges = self.badges(leaves, agents);
        for badge in &mut badges {
            let Some(pane) = self.panes.get(&badge.pane) else {
                continue;
            };
            let process = pane.terminal.read(cx).process.clone();
            badge.face = mark::head_tile(Some(badge), process.as_deref()).face;
        }
        badges
    }
}
