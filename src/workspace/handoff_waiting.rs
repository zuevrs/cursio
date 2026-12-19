//! The hand-offs that were made and that their agent has not read yet, held against what was written down for the work (`handoff::waiting`).
//!
//! A switch writes the words of its hand-off to a file at the go and says where the file is to the new agent, which reads it later: at once, or, where the last turn ended well, with the person's next
//! message, which may be hours away. What was written down for the work can change in that time, and the person can only change it in places that this window knows: the card of the assistant (a
//! decision kept, corrected, made narrower, taken back, or all of them), the sheet of the assistant, and its being put away or brought back. Each of them asks for the files to be made again from what is
//! kept now. A change that another window or another program makes is not seen here: the next hand-off reads it, and one that was written already says what it said.

use super::*;
use crate::handoff::waiting::Waiting;

/// The most hand-offs that are held: the oldest go first. A hand-off holds the words of one switch and the paths of its files.
const MOST_HELD: usize = 16;

impl Workspace {
    /// A switch made the hand-off that `waiting` holds, and the new agent is in `pane`: it is held where it carried anything of what was written down, which is all that can be taken back.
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
    /// holds nothing any more. What cannot be read now, or a file that something else changed, stays as it is.
    pub(super) fn mend_waiting_hand_offs(&mut self) -> usize {
        let panes = &self.panes;
        self.assistants.waiting.retain(|(pane, _)| panes.contains_key(pane));
        let keeper = self.assistants.keeper.clone();
        self.assistants.waiting.iter_mut().map(|(_, waiting)| waiting.mend(keeper.as_ref())).sum()
    }
}
