//! The hand-offs that were made and that their agent has not read yet, held against what was written down for the work (`handoff::waiting`).
//!
//! A switch writes the words of its hand-off to a file at the go and says where the file is to the new agent, which reads it later: at once, or, where the last turn ended well, with the person's next
//! message, which may be hours away. A hand-off to a new tab (`handoff.rs`) does the same, and the agent of the tab reads the file when it is up. What was written down for the work can change in that
//! time, and the person can only change it in places that this window knows: the card of the assistant (a
//! decision kept, corrected, made narrower, taken back, or all of them), the sheet of the assistant, and its being put away or brought back. Each of them asks for the files to be made again from what is
//! kept now. A change that another window or another program makes is not seen here: the next hand-off reads it, and one that was written already says what it said.
//!
//! A hold belongs to the pane that the agent is in. It goes with the pane (a tab that is closed and not kept has no agent that will read the file, and the file stays as a record), follows it where the
//! pane is replaced by another (`Try again` after a start that failed), and stays while the server keeps the programs of a closed tab for it to be reopened.

use super::*;
use crate::handoff::waiting::Waiting;

/// The most hand-offs that are held: the oldest go first. A hand-off holds the words of one switch and the paths of its files.
const MOST_HELD: usize = 16;

impl Workspace {
    /// A switch, or a hand-off to a new tab, made the hand-off that `waiting` holds, and the new agent is in `pane`: it is held where it carried anything of what was written down, which is all that can be
    /// taken back.
    pub(super) fn hold_hand_off(&mut self, pane: PaneId, waiting: Waiting) {
        if !waiting.carries() {
            return;
        }
        let held = &mut self.assistants.waiting;
        held.retain(|(was, _)| *was != pane);
        held.push((pane, waiting));
        let over = held.len().saturating_sub(MOST_HELD);
        held.drain(..over);
    }

    /// What was written down for the work changed: the files of the hand-offs that are held are made again from what the keeper says now, and how many were written is said. A Thread that is closed
    /// holds nothing any more, unless its program is kept alive for the tab to be reopened (`closed_kept.rs`): the agent that comes back with the tab has not read its file either. What cannot be read
    /// now, or a file that something else changed, stays as it is.
    pub(super) fn mend_waiting_hand_offs(&mut self) -> usize {
        let kept = self.kept_panes();
        let panes = &self.panes;
        self.assistants.waiting.retain(|(pane, _)| panes.contains_key(pane) || kept.contains(pane));
        let keeper = self.assistants.keeper.clone();
        self.assistants.waiting.iter_mut().map(|(_, waiting)| waiting.mend(keeper.as_ref())).sum()
    }

    /// The pane `new` took the place of `old` (`swap_in_pane`: the Thread was begun again, or went on in the agent's other form): the hand-off that waited in the one waits in the other, for the file that
    /// holds its words is still the one that the agent there is to read.
    pub(super) fn hand_off_moved(&mut self, old: PaneId, new: PaneId) {
        for (pane, _) in &mut self.assistants.waiting {
            if *pane == old {
                *pane = new;
            }
        }
    }
}
