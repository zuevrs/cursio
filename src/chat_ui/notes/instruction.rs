//! The note that says an instruction file changed after the session began (`fix172` t5): the words of `chat::instruction_note`, whole, and at their end one
//! plain button, `New Thread`, which asks the window for a new Thread in this one's place, in the same folder with the same agent, as `/new` does. The row is
//! `button.rs`'s.

use super::*;

/// The word of the button.
const NEW_THREAD: &str = tr_const!("New Thread");

/// The row of the note number `ix`: its words and its button.
pub(super) fn row(ix: usize, text: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let offer = button::Offer {
        label: tr!(NEW_THREAD),
        words: "chat-note-instruction",
        button: "chat-note-instruction-new",
        bad: false,
        press: ChatView::new_thread_from_note,
    };
    button::row(ix, text, offer, theme, view, cx)
}

impl ChatView {
    /// The button of the note: a new Thread in this one's place. Not while the agent is at work or asks something: a new Thread lets go of the one that
    /// runs, and a press that ended a turn by accident would lose it (`/new` says the same words).
    pub(super) fn new_thread_from_note(&mut self, cx: &mut Context<Self>) {
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy {
            self.quiet(tr!("The agent is at work. Stop it first, then start a new Thread."), cx);
            return;
        }
        cx.emit(ChatEvent::NewChat);
    }
}
