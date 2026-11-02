//! The note that says a session cannot be opened in this Thread and that a new tab opens it (`fix172` t2b): omp's `/resume` window asked for a session of another
//! folder, or by its id, which omp cannot open in a Thread that is up (`omp_rpc::SESSION_OF_ANOTHER_FOLDER`, `SESSION_BY_ITS_ID`). The Thread stays as it was and the
//! note says why; at the end of its words one plain button, `New tab`, opens that session in a new tab where it was made, as the window's own `New tab` does.
//! The note is one of the Thread's own rows; the session is what the window asked for last (`remember_refusal`), so only the notes that came after that ask
//! have the button.

use super::*;
use crate::sessions::Past;

/// The word of the button, the same as the window of the sessions has for it.
const NEW_TAB: &str = "New tab";

/// The row of the note number `ix`: its words and its button.
pub(super) fn row(ix: usize, text: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let offer = button::Offer {
        label: NEW_TAB,
        words: "chat-note-refused",
        button: "chat-note-refused-tab",
        bad: true,
        press: ChatView::open_refused_in_a_new_tab,
    };
    button::row(ix, text, offer, theme, view, cx)
}

impl ChatView {
    /// The session that is asked for in this Thread, with how many rows the Thread had when it was asked: the note that says it cannot be opened here comes
    /// after them, and its button opens exactly this session in a new tab.
    pub(in crate::chat_ui) fn remember_refusal(&mut self, past: &Past, cx: &App) {
        let rows = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        self.refused_open = Some((rows, past.clone()));
    }

    /// The session that the note number `ix` is about, when it came after the last ask.
    pub(super) fn refused_for(&self, ix: usize) -> Option<Past> {
        self.refused_open.as_ref().filter(|(after, _)| ix >= *after).map(|(_, past)| past.clone())
    }

    /// The button of the note: the session in a new tab, and this Thread as it is.
    pub(super) fn open_refused_in_a_new_tab(&mut self, cx: &mut Context<Self>) {
        let Some((_, past)) = self.refused_open.clone() else { return };
        cx.emit(ChatEvent::ResumeOmp(Box::new(past)));
    }
}
