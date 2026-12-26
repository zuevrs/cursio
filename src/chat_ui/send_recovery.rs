//! The way back to a message that the line lost after the field had let go of it.
//!
//! A message leaves the field when the line to the session server takes it, and what became of it is told afterwards, once (`Terminal::hear_attempt`): it never left, or the line ended
//! before the server was heard to have read it. The pane's book (`terminal::sends`) then still has the words as the field held them, the chips that stood in them and the paths of the
//! files that went along, and the Thread says so in a plain note. Nothing is said again by the window, and nothing is guessed from the words: the Up arrow in an EMPTY field brings the
//! message that was lost first back, as it brings back what was sent (`recall_step`), and the person reads it and presses Return, or does not. A field that holds anything (words, files,
//! a message that is being changed) keeps its arrow, so that what was written after is never written over, and the book keeps the message for a field that is empty.

use super::*;

impl ChatView {
    /// Whether nothing stands in the field that a message could be put over.
    fn field_is_free(&self, cx: &App) -> bool {
        self.composer.read(cx).value().is_empty() && self.files.is_empty() && self.edit_session.is_none()
    }

    /// The Up arrow in an empty field, when the book of the pane has a message that the line lost: the one that was lost first comes back into the field with its chips, and its files are
    /// attached again as a person attaches them (`put_words_in_field`, which `Put in field` and `Edit` come back through too: a file that is gone is said so, in the words that attaching
    /// always has, and the words come back without it). Nothing is sent. The book lets go of the message once the field holds it: a file whose folder does not answer turns the press away
    /// with that file named, the field, the files and the book stay as they were, and the same press brings the message, once and whole, when the folder is back (the window after a restart
    /// has no other copy of it than the book's). The field is empty, so the files have all the room that a message has. Whether the key was this one's: with anything in the field it is not, and the
    /// message stays in the book; a press that was turned away is, for the history would answer it with a message of its own, and this one would wait behind that.
    pub(super) fn bring_back_unsent(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.field_is_free(cx) || !self.terminal.read(cx).has_lost_send() {
            return false;
        }
        let Some(sent) = self.terminal.read(cx).sends().first_lost().cloned() else { return false };
        // A reused pane may still hold the previous account's or child's attempt.
        let now = self.who_now(cx);
        if sent.trace.who.moved_to(&now).is_some() {
            return true;
        }
        if !self.put_words_in_field(&sent.words, &sent.chips, &sent.files, window, cx) {
            return true;
        }
        // The message is no longer the book's: its file must not offer it again in the next window.
        self.terminal.update(cx, |terminal, _| terminal.take_lost_send());
        self.sends_save_now(cx);
        cx.notify();
        true
    }
}
