//! The way back to a message that the line lost after the field had let go of it.
//!
//! A message leaves the field when the line to the session server takes it, and what became of it is told afterwards, once (`Terminal::hear_attempt`): it never left, or the line ended
//! before the server was heard to have read it. The pane's book (`terminal::sends`) then still has the words as the field held them, the chips that stood in them and the paths of the
//! files that went along, and the Thread says so in a plain note. Nothing is said again by the window, and nothing is guessed from the words: the Up arrow in an EMPTY field brings the
//! message that was lost first back, as it brings back what was sent (`recall_step`), and the person reads it and presses Return, or does not. A field that holds anything (words, files,
//! a message that is being changed) keeps its arrow, so that what was written after is never written over, and the book keeps the message for a field that is empty.

use super::*;
use crate::scrollsave::SavedChip;
use crate::session::Attempt;
use crate::terminal::Sent;

impl ChatView {
    /// A message that `tell_followed` gave to the line is kept in the book of the pane, as the field held it: `words` are its value and not the text that was cut for the agent, so that
    /// what comes back is what was written, and `chips` stood in them.
    pub(super) fn follow_send(&mut self, attempt: Attempt, words: String, chips: Vec<SavedChip>, files: Vec<String>, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, _| terminal.follow_send(Sent::new(attempt, words, chips, files)));
    }

    /// Whether nothing stands in the field that a message could be put over.
    fn field_is_free(&self, cx: &App) -> bool {
        self.composer.read(cx).value().is_empty() && self.files.is_empty() && self.edit_session.is_none()
    }

    /// The Up arrow in an empty field, when the book of the pane has a message that the line lost: the one that was lost first comes back into the field with its chips, and its files are
    /// attached again as a person attaches them (a file that is gone is said so, in the words that attaching always has, and the words come back without it). Nothing is sent. Whether the
    /// key was this one's: with anything in the field it is not, and the message stays in the book.
    pub(super) fn bring_back_unsent(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.field_is_free(cx) || !self.terminal.read(cx).has_lost_send() {
            return false;
        }
        let Some(sent) = self.terminal.update(cx, |terminal, _| terminal.take_lost_send()) else { return false };
        let content = prompt_chips::restored(&sent.words, &sent.chips);
        self.composer.update(cx, |input, cx| {
            input.set_value(content, window, cx);
            input.set_cursor_position(end_of(&sent.words), window, cx);
        });
        // What is on the field is no message of the history, and the offers that the field had are not for these words.
        self.recall.let_go();
        self.empty = sent.words.trim().is_empty();
        self.offering = None;
        self.draft_edited = true;
        let files: Vec<PathBuf> = sent.files.iter().map(PathBuf::from).collect();
        if !files.is_empty() {
            self.attach(&files, cx);
        }
        self.draft_save_now(cx);
        cx.notify();
        true
    }
}
