//! The end of the app, or the close of its window, as it meets the words of a dictation that were kept for the person to put in (`workspace/dictation_leave.rs`).
//!
//! Those words are held in memory by the pane they were said for, in whichever Computer's window it is, and nothing else holds them: a quit would take them with no word said. Quit, Quit and End All
//! Panes and the close of the window ask first, as they do for text that was changed and not saved (`texts_wait`) and for the message that a spoken conversation has not sent (`call_message_waits`).

use super::*;

impl Shell {
    /// Whether the end of the app, or the close of the window, waits for the answer to a question about the words that dictations kept for the person to put in, in any pane of any Computer's window
    /// and of the windows that hold an agent taken out of them: the first press says how many panes keep some and the end waits, the same press again, after the time to read it, goes on
    /// (`Workspace::ask_before_dropping_kept_words`). A press that is not the answer, or one that is left to lapse, changes nothing: every word stays where it was, offered over its pane for `Insert` and
    /// `Dismiss`, and nothing is inserted, sent or kept elsewhere. A window that is only put away lets go of none of it, and a run that is scripted is asked as well. The question is put in the window in
    /// front, where it is read: the panes may be in another tab, or on another Computer. True when it asked and the end waits.
    pub(super) fn kept_words_wait(&mut self, cx: &mut Context<Self>) -> bool {
        let mut kept = Vec::new();
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                kept.extend(workspace.read(cx).kept_words_everywhere(cx));
            }
        }
        if kept.is_empty() {
            return false;
        }
        let front = self.workspace().unwrap_or_else(|| self.local());
        !front.update(cx, |workspace, cx| workspace.ask_before_dropping_kept_words(&kept, false, cx))
    }
}
