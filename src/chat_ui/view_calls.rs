//! The choice `Calls in a Thread` of the settings, as a Thread that is open takes it up: a run of calls becomes one closed line, or each call gets its
//! row back, with no restart, and the list stays where the reader stands. How the rows are set either way is `Calls` (`list_slots`).

use super::*;

impl ChatView {
    /// Tells the Thread which of the four ways the work of a turn is set in (`Config::thread_calls`; b3269 added `diff-focus` and `detailed`): `grouped` is a run of two or more rows of work as one closed
    /// line, and the others are a row for each call. Every row is set again from the first of the conversation, since the runs are not the same ones, and what the reader opened was kept by the first row
    /// of a run, which is not the same row now. What the reader opened or shut is not kept where the way changes what is open at rest (an edit's diff, a command's output): it was pressed against the other rows.
    pub fn set_calls(&mut self, wanted: Calls, cx: &mut Context<Self>) {
        if wanted == self.calls {
            return;
        }
        if (wanted.opens_diffs(), wanted.opens_output()) != (self.calls.opens_diffs(), self.calls.opens_output()) {
            self.flipped.retain(|key| !key.starts_with("tool-"));
        }
        self.calls = wanted;
        self.folds.clear();
        let caught_up = self.terminal.read(cx).chat().is_some_and(|log| log.told == self.told) && !self.states.read(cx).hides_the_list(cx);
        if !caught_up {
            // The list is not built from what the Thread holds yet (see `set_thoughts_shown`): `sync` sets every row when the Thread is ready.
            self.slots.clear();
            return;
        }
        self.set_rows_again(cx);
    }
}
