//! The lines that a card leaves out between its first lines and its last, read when the person asks for them.
//!
//! A card that opens to all that a command printed sets the first lines of it, the last, and one row that says how many lie between (`chat::filed_output`). Those lines are in a file of Cursio's
//! own, and that row has a way to the next of them (`rows::middle_control`). A press reads them from the file on a thread of its own and puts them into the card where they belong, between
//! the first lines and the row that stands for the rest (`ChatLog::middle_given`): the Thread is never held while a file is read, the lines come in their order, and a result that comes
//! after the card has changed is let go of.

use super::*;
use crate::chat::filed_output;

impl ChatView {
    /// The press of the way to the next lines that the card of the call `id` leaves out, which is the item `row`. Nothing is done where the card has none to read.
    pub(super) fn read_middle(&mut self, id: String, row: usize, cx: &mut Context<Self>) {
        let Some(ask) = self.terminal.read(cx).chat().and_then(|log| log.middle_ask(&id)) else { return };
        // The list lets go of the end that it follows, as it does where a row is opened (`toggle`): what is read grows where the row of the gap was, and must not carry the card away.
        let near = self.near_the_end(cx);
        self.list.update(cx, |list, cx| list.press(cx));
        let reading = ask.clone();
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { reading.read() }).await;
            this.update(cx, |this, cx| this.middle_read(&id, row, near, &ask, read, cx)).ok();
        })
        .detach();
    }

    /// What was read for `ask` put into the card, and the card measured again where it changed. Nothing is done where the Thread has changed since (it was told again from its start, the call
    /// ended again, or the lines were put in by an earlier press of the same way): the read is let go of.
    fn middle_read(&mut self, id: &str, row: usize, near: bool, ask: &filed_output::Ask, read: Option<Vec<Detail>>, cx: &mut Context<Self>) {
        if !self.terminal.update(cx, |terminal, cx| terminal.chat_middle(id, ask, read, cx)) {
            return;
        }
        if let Some(rows) = self.list_rows_of(row) {
            self.list.update(cx, |list, cx| list.remeasure_items(rows, cx));
        }
        self.keep_the_end(near, cx);
        cx.notify();
    }
}
