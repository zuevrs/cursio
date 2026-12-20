//! The words of a spoken call among the rows of the Thread.
//!
//! The Thread shows ONE line for a call, and its words stay behind that line. While the conversation is on, the line is its strip (`call_strip.rs`), with what was said in the transcript that the
//! picture of lines opens. Once it ended, the line is the one that it left (`notes/call_end.rs`), and the button on it, `Replies`, brings the words back among the rows. Which of the Thread's
//! rows are those words is `ChatLog::call_talk`: the messages that the call handed over and the agent's short answer to each, and nothing of what the agent did, asked or was refused, nor of what
//! the person typed. The list is set from that answer, read off the log each time the list is set (`sync`), and a change of it sets the whole list again, for a row that is left out is nothing to the
//! rows round it (`list_slots::slots_hiding_talk`). The log keeps every row whole and in order, so a Thread that is told again, or a window that is made over it, has them all.
//!
//! No place that the person goes to is a row with no height: a Find hit, a tick of the rail, `Show in Thread` and `Replies` all ask for a place (`reveal_how`), and the words of the call that
//! place is in come back among the rows first, and stay for as long as the Thread is open, unless the person puts them away again (`Hide replies`).

use super::*;
use crate::call_panel::What;

impl ChatView {
    /// The number of the call whose strip stands over the Thread now, in whatever stage it is in.
    pub(super) fn live_call(&self) -> Option<u64> {
        match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { snapshot }) => Some(snapshot.call.0),
            _ => None,
        }
    }

    /// The numbers of the items that a line stands for now, in order: the ones that the list is set without.
    pub(super) fn talk_now(&self, log: &crate::chat::ChatLog) -> Vec<usize> {
        log.call_talk(self.live_call(), &self.call_shown)
    }

    /// The call that begins or ends: the list is set again where the words that a line stands for are not what they were, which `sync` finds out.
    pub(super) fn words_follow_call(&mut self, cx: &mut Context<Self>) {
        self.reveal.dirty = true;
        self.sync(cx);
    }

    /// Brings the words of the call that the item at `ix` is among back among the rows, where the list leaves them out: the place that was asked for is then a row of its own. They stay for as long
    /// as the Thread is open. Nothing is done for an item that has a row already.
    pub(super) fn unfold_talk_at(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.talk.binary_search(&ix).is_err() {
            return;
        }
        let Some(call) = self.terminal.read(cx).chat().and_then(|log| log.call_of_talk(ix)) else { return };
        if !self.call_shown.contains(&call) {
            self.call_shown.push(call);
        }
        self.words_follow_call(cx);
    }

    /// Whether the words of the call that began at the item `first` were asked for among the rows (`Hide replies` is what the line of the call says then).
    pub(crate) fn call_words_shown(&self, first: usize, cx: &App) -> bool {
        self.terminal.read(cx).chat().and_then(|log| log.call_of_row(first)).is_some_and(|call| self.call_shown.contains(&call))
    }

    /// Puts the words of the call that began at the item `first` away again, behind the line that stands for them.
    pub(super) fn hide_call_words(&mut self, first: usize, cx: &mut Context<Self>) {
        let Some(call) = self.terminal.read(cx).chat().and_then(|log| log.call_of_row(first)) else { return };
        self.call_shown.retain(|shown| *shown != call);
        self.words_follow_call(cx);
        cx.notify();
    }
}
