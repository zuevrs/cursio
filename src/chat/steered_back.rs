//! A steer that the agent did not take: the message that was moved into the turn waits again.
//!
//! The program tells a message that waits as `Event::User { queued: true }`, and it is always a message of its own: the same words said twice are two messages, whatever the rows before them say, and
//! a window never takes one message for another by the words and the files that they have. A message that a steer put into the turn and that the agent did not take comes back by an event of its own
//! (`Event::SteerGivenBack`, told by `Engine::give_back_steer`), which is how the program says which message it is. The row that the steer made (`ChatLog::was_steered`) is the one that goes back to
//! the front of the rows that wait, as the program's queue holds it.

use super::{ChatLog, Item};

impl ChatLog {
    /// The program says that a steer was not taken (`Event::SteerGivenBack`): the message that was moved into the turn waits again, first among the rows that wait. Its row in the turn is made again as
    /// a row that waits, and keeps what it was said by. Where no row stands for it (a Thread that was told only the end of the story) the message is a row that waits, and nothing is taken out.
    pub(super) fn steer_given_back(&mut self, text: String, files: Vec<String>) {
        let text = crate::chat_restart::displayed_user_text(&text).to_string();
        let from = self.steered_row_of(&text, &files);
        let spoken = from.is_some_and(|at| self.is_spoken_row(at));
        if let Some(at) = from {
            self.items.remove(at);
            // The row is no longer in the turn: it has no mark, and the marks of the rows after it stand one place nearer the top.
            self.steered.retain(|(row, _)| *row != at);
            for (row, _) in &mut self.steered {
                if *row > at {
                    *row -= 1;
                }
            }
        }
        let first_queued = self.tail();
        self.touch(from.unwrap_or(first_queued));
        self.items.insert(first_queued, Item::User { text, queued: true, files });
        if spoken {
            self.mark_spoken_row(first_queued);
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
