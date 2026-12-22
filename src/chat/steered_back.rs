//! A steer that the agent did not take: the message that was moved into the turn waits again.
//!
//! The program tells a message that waits as `Event::User { queued: true }`, and it is always a message of its own: the same words said twice are two messages, whatever the rows before them say, and
//! a window never takes one message for another by the words and the files that they have. A message that a steer put into the turn and that the agent did not take comes back by an event of its own
//! (`Event::SteerGivenBack`, told by `Engine::give_back_steer`), which is how the program says which message it is. The row that the steer made (`ChatLog::was_steered`) is the one that goes back to
//! the front of the rows that wait, as the program's queue holds it, and it keeps its name.

use super::{ChatLog, Item};

impl ChatLog {
    /// The program says that a steer was not taken (`Event::SteerGivenBack`): the message that was moved into the turn waits again, first among the rows that wait. It is the same row: it goes down past
    /// the rows that the turn has made since, to the front of the rows that wait, with its name and what it was said by (a reply's sheet pinned it by that name, and a name that is kept tells that the
    /// message waits, where a row made again would tell that it is gone). Where no row stands for it (a Thread that was told only the end of the story) the message is a row that waits, and nothing is
    /// taken out.
    pub(super) fn steer_given_back(&mut self, text: String, files: Vec<String>) {
        let text = crate::chat_restart::displayed_user_text(&text).to_string();
        let first_queued = self.tail();
        let Some(at) = self.steered_row_of(&text, &files) else {
            self.touch(first_queued);
            self.items.insert(first_queued, Item::User { text, queued: true, files });
            return;
        };
        self.touch(at);
        // One place at a time, so that the name goes with the row (`Rows::swap`), to the place before the rows that wait: a row that is not queued stands before them, so it is never above its own place.
        let to = first_queued.saturating_sub(1).max(at);
        for row in at..to {
            self.items.swap(row, row + 1);
        }
        if let Some(Item::User { queued, .. }) = self.items.get_mut(to) {
            *queued = true;
        }
        // The row is no longer in the turn: it has no mark, and the marks of the rows that it went past stand one place nearer the top.
        self.steered.retain(|(row, _)| *row != at);
        for (row, _) in &mut self.steered {
            if *row > at && *row < first_queued {
                *row -= 1;
            }
        }
    }

    /// The row of the turn that goes on that a steer moved the message in `text` and `files` into: the last row that has the mark of a steer (`was_steered`) and says so. A row that has no mark (the
    /// agent took the message into a turn that this window was not told of) is found by what it says, among the messages of the turn from the one after the one that began it: the message that began
    /// the turn was not steered, unless it has the mark. This only finds the row of a message that the program says came back; it never makes one message another's.
    fn steered_row_of(&self, text: &str, files: &[String]) -> Option<usize> {
        let from = self.run_start();
        let says = |at: usize| {
            matches!(self.items.get(at), Some(Item::User { text: held, queued: false, files: held_files }) if held.as_str() == text && held_files.as_slice() == files)
        };
        let marked = self.steered.iter().map(|(row, _)| *row).filter(|row| *row >= from && self.was_steered(*row) && says(*row)).max();
        if marked.is_some() {
            return marked;
        }
        let first = (from..self.items.len()).find(|at| matches!(self.items.get(*at), Some(Item::User { queued: false, .. })))?;
        let begin = if self.was_steered(first) { first } else { first + 1 };
        (begin..self.items.len()).rev().find(|at| says(*at))
    }
}
