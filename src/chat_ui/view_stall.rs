//! `Stop and send again`, the one press that a stalled stream is offered (`live_line::stall_for`): the turn is stopped, as the Stop beside it stops it, and the SAME words and files that began it
//! are said once more when the stop is over, as `Try again` says them for a turn that did not end well (`retry`). Nothing here begins by itself: the offer is a button, and the stop and the
//! words go on its press and on nothing else.
//!
//! What the press waits for is kept in `ChatView::send_again`. It is let go in the frame in which the turn is over, whether it said the words (the turn ended as a Stop or a failure ends it,
//! and it is still the turn that the press was made for) or not (the turn ended well on its own, or the person said something else meanwhile): a message is never said that was not the
//! turn's own, and never twice.

use super::*;

/// The turn that the press of `Stop and send again` stopped, and what began it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SendAgain {
    text: String,
    files: Vec<String>,
}

impl SendAgain {
    /// Whether the turn that ended (`retry`) is the one that this press stopped: its words and its files are the same.
    fn is_of(&self, retry: &chat::Retry) -> bool {
        retry.text == self.text && retry.files == self.files
    }
}

impl ChatView {
    /// The press of `Stop and send again` on the line over the rows: the turn that is at work is stopped (`stop`) and its message is kept to be said once more when the stop is over
    /// (`send_again_follows`). A press that comes after the turn ended, or for a turn that has no message of the person's to say again, stops nothing. A second press before the stop is over is the first one again.
    pub(super) fn stop_and_send_again(&mut self, cx: &mut Context<Self>) {
        if self.send_again.is_some() {
            return;
        }
        let said = self.terminal.read(cx).chat().and_then(|log| log.turn_message());
        let Some((text, files)) = said else { return };
        self.stop(cx);
        // Kept only where the stop was sent: a Thread that is not reached has stopped nothing, and the press that was not heard is no promise to say the words.
        if self.stop_stands(cx) {
            self.send_again = Some(SendAgain { text, files });
        }
        cx.notify();
    }

    /// The Thread changed: where a press of `Stop and send again` waits for the turn to be over, and it is, the words are said once more if the turn is still the one that was stopped, and the press
    /// is let go of either way.
    pub(super) fn send_again_follows(&mut self, cx: &mut Context<Self>) {
        let Some(waiting) = self.send_again.clone() else { return };
        let (at_work, stopped) = match self.terminal.read(cx).chat() {
            Some(log) => (log.working.is_some(), log.retry().filter(|retry| waiting.is_of(retry))),
            None => (false, None),
        };
        if at_work {
            return;
        }
        self.send_again = None;
        if let Some(retry) = stopped {
            self.say_again(retry.text, retry.files, cx);
        }
    }
}
